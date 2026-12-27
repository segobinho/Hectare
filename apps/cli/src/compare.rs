//! Salva uma leitura e mostra o que mudou desde outra.

use crate::{
    args::{DiffArgs, SaveArgs},
    is_complete,
    report::printable,
    scan_with_progress,
};
use hectare_core::{ByteSize, Timestamp, Tree};
use hectare_scan::volume_of;
use hectare_snapshot::{
    Case, Change, Comparison, Details, Export, Info, Library, Saved, Table, VolumeInfo, read,
    replace,
};
use jiff::tz::TimeZone;
use std::{
    error::Error,
    fs::File,
    io::{self, BufReader, BufWriter, Write},
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};

/// Quantos arquivos a tela mostra, se ninguém disser.
const SHOWN: usize = 20;

/// Varre e salva. Devolve se tudo pôde ser lido.
pub(crate) fn save(args: &SaveArgs) -> Result<bool, Box<dyn Error>> {
    let scan = scan_with_progress(&args.read.path, &args.read.how)?;
    let details = details(&scan.tree)?;
    let saved = match &args.output {
        Some(path) => {
            hectare_snapshot::save(path, &scan.tree, details)?;
            Saved::open(path.clone())?
        }
        None => {
            let library = Library::standard().ok_or("o sistema não informou a pasta de dados")?;
            library.add(&scan.tree, details, &TimeZone::system())?
        }
    };
    let mut output = io::stdout().lock();
    writeln!(
        output,
        "{} salvos em {} ({})",
        saved.info.disk,
        printable(&saved.path.to_string_lossy()),
        ByteSize::new(saved.bytes)
    )?;
    output.flush()?;
    Ok(is_complete(&scan))
}

/// Compara e mostra. Devolve se tudo pôde ser comparado.
pub(crate) fn diff(args: &DiffArgs) -> Result<bool, Box<dyn Error>> {
    let (old, before) = open(&args.before)?;
    let (new, after) = match &args.after {
        Some(path) => open(path)?,
        None => {
            let scan = scan_with_progress(&root_path(&old.root)?, &args.how)?;
            (Info::of(&scan.tree, details(&scan.tree)?), scan.tree)
        }
    };
    if !old.is_same_place(&new) {
        let [old, new] = [&old, &new].map(|info| String::from_utf8_lossy(&info.root));
        let problem = format!("as leituras são de pastas diferentes: {old} e {new}");
        return Err(printable(&problem).into());
    }
    let case = Case::of(&new.root);
    let (before, after) = (Arc::new(before), Arc::new(after));
    let comparison = Comparison::new(before, after, case, &AtomicBool::new(false))
        .ok_or("a comparação foi cancelada")?;
    let mut screen = BufWriter::new(io::stdout().lock());
    if args.csv || args.json {
        write_data(&mut screen, &comparison, args)?;
    } else {
        write_text(&mut screen, &comparison, [&old, &new], args.top)?;
    }
    screen.flush()?;
    let root = comparison.root();
    Ok(root.change != Change::Unknown && !comparison.has_unknown(root.item))
}

fn open(path: &Path) -> Result<(Info, Tree), Box<dyn Error>> {
    let named = |error: &dyn Error| {
        let path = printable(&path.to_string_lossy());
        format!("{path}: {}", crate::describe(error))
    };
    let file = File::open(path).map_err(|error| named(&error))?;
    let read = read(&mut BufReader::new(file), &AtomicBool::new(false));
    Ok(read.map_err(|error| named(&error))?)
}

/// Data e disco de uma leitura que acabou de ser feita.
fn details(tree: &Tree) -> Result<Details, Box<dyn Error>> {
    let root = root_path(tree.root().name())?;
    let volume = volume_of(&root);
    Ok(Details {
        taken: Timestamp::now(),
        volume: VolumeInfo {
            id: volume.as_ref().and_then(|volume| volume.id),
            space: volume
                .filter(|volume| volume.root == root)
                .map(|volume| (volume.total, volume.free)),
        },
    })
}

/// O caminho da raiz, para o sistema abrir.
#[cfg(unix)]
#[expect(clippy::unnecessary_wraps, reason = "no Windows, falha")]
fn root_path(root: &[u8]) -> Result<PathBuf, Box<dyn Error>> {
    let root: &std::ffi::OsStr = std::os::unix::ffi::OsStrExt::from_bytes(root);
    Ok(root.into())
}

/// O caminho da raiz, para o sistema abrir. Falha se ele não for texto válido.
#[cfg(not(unix))]
fn root_path(root: &[u8]) -> Result<PathBuf, Box<dyn Error>> {
    Ok(str::from_utf8(root)?.into())
}

fn write_data(screen: &mut impl Write, comparison: &Comparison, args: &DiffArgs) -> io::Result<()> {
    let files = comparison.files();
    let count = args.top.unwrap_or(usize::MAX).min(files.len());
    let export = Export {
        comparison,
        rows: &files[..count],
    };
    let write = |output: &mut dyn Write| {
        if args.csv {
            export.write_csv(output, &table())
        } else {
            export.write_json(output)
        }
    };
    let Some(path) = &args.output else {
        return write(screen);
    };
    replace(path, |output| write(output))?;
    let path = printable(&path.to_string_lossy());
    writeln!(screen, "{count} arquivos em {path}")
}

fn write_text(
    output: &mut impl Write,
    comparison: &Comparison,
    [old, new]: [&Info; 2],
    top: Option<usize>,
) -> io::Result<()> {
    writeln!(output, "{}", printable(&String::from_utf8_lossy(&new.root)))?;
    writeln!(output, "de {} a {}", date(old), date(new))?;
    let root = comparison.root();
    writeln!(
        output,
        "{} antes, {} depois, {}",
        old.disk,
        new.disk,
        signed(root.difference)
    )?;
    if old.is_other_disk(new) {
        writeln!(
            output,
            "\nO disco não é o mesmo, embora o caminho seja igual."
        )?;
    }
    writeln!(output)?;
    for (change, one, many) in [
        (Change::New, "novo", "novos"),
        (Change::Grew, "maior", "maiores"),
        (Change::Shrank, "menor", "menores"),
        (Change::Gone, "sumiu", "sumiram"),
    ] {
        let count = comparison.count(change);
        let word = if count.files == 1 { one } else { many };
        let line = format!("{:>10}  {word}", count.files);
        writeln!(output, "{line:<21} {}", signed(count.difference))?;
    }
    let files = comparison.files();
    if !files.is_empty() {
        writeln!(output)?;
    }
    let top = top.unwrap_or(SHOWN);
    let separator = if cfg!(windows) { b'\\' } else { b'/' };
    for row in files.iter().take(top) {
        let tree = if row.item.after.is_some() {
            comparison.after()
        } else {
            comparison.before()
        };
        let id = row.item.after.or(row.item.before);
        let path = id
            .and_then(|id| tree.path(id, separator))
            .unwrap_or_default();
        let path = printable(&String::from_utf8_lossy(&path));
        let word = match row.change {
            Change::New => "novo",
            Change::Grew => "cresceu",
            Change::Shrank => "diminuiu",
            Change::Gone => "sumiu",
            Change::Same | Change::Unknown => "",
        };
        writeln!(output, "{:>11}  {word:<8}  {path}", signed(row.difference))?;
    }
    let hidden = files.len().saturating_sub(top);
    if hidden > 0 {
        writeln!(output, "             e mais {hidden}")?;
    }
    if root.change == Change::Unknown {
        writeln!(
            output,
            "\nNão dá para comparar: a pasta não foi lida por completo."
        )?;
    } else if comparison.has_unknown(root.item) {
        let notice = "Algumas pastas não foram lidas em uma das datas e ficaram fora da conta.";
        writeln!(output, "\n{notice}")?;
    }
    Ok(())
}

fn date(info: &Info) -> String {
    let taken = jiff::Timestamp::from_second(info.details.taken.unix()).unwrap_or_default();
    let taken = TimeZone::system().to_datetime(taken);
    taken.strftime("%d/%m/%Y %H:%M").to_string()
}

fn signed(difference: i64) -> String {
    let size = ByteSize::new(difference.unsigned_abs());
    match difference {
        0 => size.to_string(),
        1.. => format!("+{size}"),
        _ => format!("-{size}"),
    }
}

/// O terminal só fala português, e a planilha dele também.
fn table() -> Table {
    Table {
        separator: ';',
        titles: [
            "Nome",
            "Pasta",
            "O que houve",
            "Bytes antes",
            "Bytes depois",
            "Diferença em bytes",
        ]
        .map(str::to_owned),
        changes: [
            "Novo",
            "Cresceu",
            "Diminuiu",
            "Sumiu",
            "Igual",
            "Não dá para comparar",
        ]
        .map(str::to_owned),
    }
}
