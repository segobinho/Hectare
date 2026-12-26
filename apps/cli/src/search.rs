//! Resultado da busca: na tela, em planilha ou em JSON.

use crate::{
    args::SearchArgs,
    report::{printable, write_notes},
};
use hectare_analyze::{Cancel, Export, Found, Table, search};
use hectare_core::{FileKind, Timestamp};
use hectare_scan::Scan;
use jiff::tz::TimeZone;
use std::io::{self, BufWriter, Write};

/// Quantos arquivos a tela mostra, se ninguém disser.
const SHOWN: usize = 20;

/// Procura no que foi varrido e escreve onde `args` pede.
pub(crate) fn run(args: &SearchArgs, scan: &Scan) -> io::Result<()> {
    let filter = args.filter();
    let found = search(&scan.tree, &filter, Timestamp::now(), &Cancel::default());
    // Ninguém cancela esta busca.
    let found = found.unwrap_or_default();
    let mut screen = BufWriter::new(io::stdout().lock());
    if !args.csv && !args.json {
        write_text(&mut screen, scan, &found, args.top.unwrap_or(SHOWN))?;
        return screen.flush();
    }
    let count = args.top.unwrap_or(usize::MAX).min(found.hits.len());
    let export = Export {
        tree: &scan.tree,
        hits: &found.hits[..count],
    };
    match &args.output {
        Some(path) => {
            export.save(path, |export, output| write_data(export, args.csv, output))?;
            writeln!(
                screen,
                "{count} arquivos em {}",
                printable(&path.to_string_lossy())
            )?;
        }
        None => write_data(&export, args.csv, &mut screen)?,
    }
    screen.flush()
}

fn write_data(export: &Export<'_>, is_csv: bool, output: &mut impl Write) -> io::Result<()> {
    if is_csv {
        export.write_csv(output, &table(), &TimeZone::system())
    } else {
        export.write_json(output)
    }
}

fn write_text(output: &mut impl Write, scan: &Scan, found: &Found, top: usize) -> io::Result<()> {
    let separator = if cfg!(windows) { b'\\' } else { b'/' };
    let count = found.hits.len();
    let label = if count == 1 {
        "arquivo encontrado"
    } else {
        "arquivos encontrados"
    };
    writeln!(
        output,
        "{count} {label}, {} dos {} lidos",
        found.total,
        scan.tree.root().disk()
    )?;
    if !found.hits.is_empty() {
        writeln!(output)?;
    }
    for hit in found.hits.iter().take(top) {
        let path = scan.tree.path(hit.id, separator).unwrap_or_default();
        let path = printable(&String::from_utf8_lossy(&path));
        writeln!(output, "{:>10}  {path}", hit.disk.to_string())?;
    }
    let hidden = found.hits.len().saturating_sub(top);
    if hidden > 0 {
        writeln!(output, "            e mais {hidden}")?;
    }
    write_notes(output, scan)
}

/// O terminal só fala português, e a planilha dele também.
fn table() -> Table {
    Table {
        separator: ';',
        titles: ["Nome", "Pasta", "Tamanho em bytes", "Alterado", "Tipo"].map(str::to_owned),
        kinds: FileKind::ALL.map(|kind| {
            let name = match kind {
                FileKind::Video => "Vídeos",
                FileKind::Image => "Imagens",
                FileKind::Audio => "Áudio",
                FileKind::Document => "Documentos",
                FileKind::Archive => "Compactados",
                FileKind::Program => "Programas",
                FileKind::Code => "Código",
                FileKind::Other => "Outros",
            };
            name.to_owned()
        }),
    }
}
