//! A pasta em que as leituras salvas ficam.

use crate::{
    format::{Details, Info},
    read::{ReadError, read_info},
    write::write,
};
use hectare_core::Tree;
use jiff::tz::TimeZone;
use std::{
    env,
    fs::{self, File},
    io::{self, BufReader, BufWriter},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};
use tempfile::NamedTempFile;

#[cfg(test)]
mod tests;

/// Fim do nome dos arquivos de leitura salva.
pub const EXTENSION: &str = "hectare";

/// Começo e fim do nome de um arquivo que ainda está sendo gravado.
const PREFIX: &str = ".hectare-";
const UNFINISHED: &str = ".tmp";

/// Um arquivo inacabado mais velho do que isto é de um programa que foi
/// interrompido.
const ABANDONED: Duration = Duration::from_hours(24);

/// A pasta do Hectare dentro da pasta de dados da pessoa.
const FOLDER: &str = "Hectare/snapshots";

/// Uma leitura salva.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    /// Arquivo.
    pub path: PathBuf,
    /// Tamanho do arquivo em bytes.
    pub bytes: u64,
    /// Resumo do que ele guarda.
    pub info: Info,
}

impl Saved {
    /// Lê o resumo de um arquivo de qualquer pasta.
    ///
    /// # Errors
    ///
    /// Os de [`read_info`].
    pub fn open(path: PathBuf) -> Result<Self, ReadError> {
        let file = File::open(&path).map_err(ReadError::Io)?;
        let bytes = file.metadata().map_err(ReadError::Io)?.len();
        let info = read_info(&mut BufReader::new(file))?;
        Ok(Self { path, bytes, info })
    }
}

/// A pasta das leituras salvas. Ela só é criada quando algo é salvo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Library {
    folder: PathBuf,
}

impl Library {
    /// Usa `folder`, que pode ainda não existir.
    #[must_use]
    pub const fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// A pasta de quem está usando o computador, que não é sincronizada com
    /// outros. `None` se o sistema não a informar.
    #[must_use]
    pub fn standard() -> Option<Self> {
        let home = || variable("HOME");
        let data = if cfg!(windows) {
            variable("LOCALAPPDATA")?
        } else if cfg!(target_os = "macos") {
            home()?.join("Library/Application Support")
        } else {
            // A especificação XDG manda ignorar um caminho relativo.
            variable("XDG_DATA_HOME")
                .filter(|path| path.is_absolute())
                .or_else(|| Some(home()?.join(".local/share")))?
        };
        Some(Self::new(data.join(FOLDER)))
    }

    /// A pasta.
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// As leituras salvas, da mais nova para a mais antiga. Um arquivo que não
    /// abre fica de fora.
    ///
    /// # Errors
    ///
    /// Os de listar a pasta. Se ela não existir, a lista é vazia.
    pub fn list(&self) -> io::Result<Vec<Saved>> {
        let entries = match fs::read_dir(&self.folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let mut found: Vec<_> = entries
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|path| path.extension().is_some_and(|found| found == EXTENSION))
            .filter_map(|path| Saved::open(path).ok())
            .collect();
        found.sort_by(|a, b| {
            let newest = b.info.details.taken.cmp(&a.info.details.taken);
            newest.then_with(|| a.path.cmp(&b.path))
        });
        Ok(found)
    }

    /// Salva uma leitura em um arquivo novo. A data no nome usa o fuso `zone`.
    ///
    /// # Errors
    ///
    /// Os de criar a pasta e os de [`save`].
    pub fn add(&self, tree: &Tree, details: Details, zone: &TimeZone) -> io::Result<Saved> {
        fs::create_dir_all(&self.folder)?;
        self.sweep();
        let name = file_name(&Info::of(tree, details), zone);
        let mut path = self.folder.join(format!("{name}.{EXTENSION}"));
        let mut copy = 2;
        while path.try_exists()? {
            path = self.folder.join(format!("{name} ({copy}).{EXTENSION}"));
            copy += 1;
        }
        save(&path, tree, details)?;
        Saved::open(path).map_err(io::Error::other)
    }

    /// Indica se um arquivo está nesta pasta, e não em outro lugar.
    #[must_use]
    pub fn has(&self, path: &Path) -> bool {
        path.parent() == Some(&self.folder)
            && path.extension().is_some_and(|found| found == EXTENSION)
    }

    /// Exclui uma leitura salva. Só aceita um arquivo desta pasta.
    ///
    /// # Errors
    ///
    /// Os de apagar o arquivo, e [`io::ErrorKind::InvalidInput`] se ele for de
    /// outro lugar. Um arquivo que já não existe não é erro.
    pub fn remove(&self, path: &Path) -> io::Result<()> {
        if !self.has(path) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        match fs::remove_file(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    /// Apaga o que sobrou de gravações interrompidas há mais de um dia.
    fn sweep(&self) {
        let Ok(entries) = fs::read_dir(&self.folder) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let is_ours = name.starts_with(PREFIX) && name.ends_with(UNFINISHED);
            let is_old = entry
                .metadata()
                .and_then(|data| data.modified())
                .is_ok_and(|time| {
                    let age = SystemTime::now().duration_since(time);
                    age.is_ok_and(|age| age > ABANDONED)
                });
            if is_ours && is_old {
                // Sem conseguir apagar, só sobra um arquivo que ninguém usa.
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

/// Grava uma leitura em `path`, como [`replace`].
///
/// # Errors
///
/// Os de [`replace`] e os de [`write`](write()).
pub fn save(path: &Path, tree: &Tree, details: Details) -> io::Result<()> {
    replace(path, |output| write(tree, details, output))
}

/// Grava um arquivo em `path` com `write`, trocando o que houver.
///
/// O conteúdo vai antes para um arquivo ao lado. Se algo falhar no meio, o que
/// existia em `path` continua igual.
///
/// # Errors
///
/// Os de criar, escrever ou renomear o arquivo.
pub fn replace(
    path: &Path,
    write: impl FnOnce(&mut BufWriter<NamedTempFile>) -> io::Result<()>,
) -> io::Result<()> {
    let folder = match path.parent() {
        Some(folder) if folder != Path::new("") => folder,
        _ => Path::new("."),
    };
    // Se algo falhar, o arquivo temporário é apagado sozinho.
    let unfinished = tempfile::Builder::new()
        .prefix(PREFIX)
        .suffix(UNFINISHED)
        .tempfile_in(folder)?;
    let mut output = BufWriter::new(unfinished);
    write(&mut output)?;
    let unfinished = output
        .into_inner()
        .map_err(io::IntoInnerError::into_error)?;
    unfinished.as_file().sync_all()?;
    unfinished.persist(path)?;
    Ok(())
}

fn variable(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// Nome que ajuda a achar o arquivo na pasta, como `C 2026-12-27 14-30`.
fn file_name(info: &Info, zone: &TimeZone) -> String {
    let root = String::from_utf8_lossy(&info.root);
    let last = root.split(['/', '\\']).rfind(|part| !part.is_empty());
    let name: String = last
        .unwrap_or("raiz")
        .chars()
        .filter(|letter| !letter.is_control() && !r#"<>:"/\|?*"#.contains(*letter))
        .take(40)
        .collect();
    let name = name.trim_matches([' ', '.']);
    let name = if name.is_empty() { "pasta" } else { name };
    let taken = jiff::Timestamp::from_second(info.details.taken.unix()).unwrap_or_default();
    let taken = zone.to_datetime(taken).strftime("%Y-%m-%d %H-%M");
    format!("{name} {taken}")
}
