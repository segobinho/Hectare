//! Temas do programa e os da pasta de temas da pessoa.

use crate::theme::{Theme, ThemeError, ThemeProblem};
use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

#[cfg(test)]
mod tests;

/// Tema usado no primeiro uso e quando o escolhido some.
pub const DEFAULT_THEME: &str = "aerial";

/// Um arquivo maior que isto não é um tema. Evita ler algo enorme por engano.
const LARGEST_FILE: u64 = 1024 * 1024;

const BUILT_IN: [(&str, &str); 4] = [
    ("aerial", include_str!("../assets/themes/aerial.json")),
    ("graphite", include_str!("../assets/themes/graphite.json")),
    ("blueprint", include_str!("../assets/themes/blueprint.json")),
    ("contrast", include_str!("../assets/themes/contrast.json")),
];

/// Todos os temas que podem ser usados.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Library {
    /// Primeiro os do programa, depois os da pessoa, em ordem de arquivo.
    pub themes: Vec<LibraryTheme>,
    /// Arquivos da pasta que não puderam ser usados.
    pub failures: Vec<Failure>,
}

/// Um tema e o nome que o identifica nas preferências.
#[derive(Clone, Debug, PartialEq)]
pub struct LibraryTheme {
    /// Nome do arquivo, sem a extensão.
    pub id: String,
    /// O tema.
    pub theme: Theme,
}

/// Um arquivo de tema com erro.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    /// Nome do arquivo.
    pub file: String,
    /// O que há de errado.
    pub error: ThemeError,
}

/// Nome, tamanho e data dos arquivos da pasta. Muda quando algum deles muda.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Signature(Vec<(PathBuf, u64, Option<SystemTime>)>);

impl Library {
    /// Lê os temas do programa e os da pasta. Uma pasta que não existe conta
    /// como vazia.
    ///
    /// Um arquivo com o nome de um tema do programa fica no lugar dele.
    #[must_use]
    pub fn load(folder: Option<&Path>) -> Self {
        let mut library = Self::default();
        for (id, text) in BUILT_IN {
            library.add(id.to_owned(), format!("{id}.json"), Theme::parse(text));
        }
        for (path, size, _) in signature(folder).0 {
            let (Some(id), Some(file)) = (path.file_stem(), path.file_name()) else {
                continue;
            };
            let read = if size > LARGEST_FILE {
                Err(ThemeProblem::Unreadable.into())
            } else {
                fs::read_to_string(&path)
                    .map_err(|error| match error.kind() {
                        io::ErrorKind::InvalidData => ThemeProblem::Syntax.into(),
                        _ => ThemeProblem::Unreadable.into(),
                    })
                    // O Bloco de Notas pode gravar esta marca no começo.
                    .and_then(|text| Theme::parse(text.trim_start_matches('\u{FEFF}')))
            };
            let id = id.to_string_lossy().into_owned();
            library.add(id, file.to_string_lossy().into_owned(), read);
        }
        library
    }

    /// Procura um tema pelo identificador.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&Theme> {
        let found = self.themes.iter().find(|entry| entry.id == id)?;
        Some(&found.theme)
    }

    /// Mantém a versão anterior do tema `id` se o arquivo dele agora tem erro.
    pub(crate) fn keep_failed(&mut self, id: &str, old: &Self) {
        let failed = self
            .failures
            .iter()
            .any(|failure| Path::new(&failure.file).file_stem() == Some(OsStr::new(id)));
        if !failed {
            return;
        }
        let Some(theme) = old.get(id).cloned() else {
            return;
        };
        match self.themes.iter_mut().find(|entry| entry.id == id) {
            Some(entry) => entry.theme = theme,
            None => self.themes.push(LibraryTheme {
                id: id.to_owned(),
                theme,
            }),
        }
    }

    fn add(&mut self, id: String, file: String, theme: Result<Theme, ThemeError>) {
        match theme {
            Err(error) => self.failures.push(Failure { file, error }),
            Ok(theme) => match self.themes.iter_mut().find(|entry| entry.id == id) {
                Some(entry) => entry.theme = theme,
                None => self.themes.push(LibraryTheme { id, theme }),
            },
        }
    }
}

/// Resume o estado da pasta, para saber se vale a pena ler de novo.
#[must_use]
pub fn signature(folder: Option<&Path>) -> Signature {
    let entries = folder.and_then(|folder| fs::read_dir(folder).ok());
    let mut files: Vec<_> = entries
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let is_theme = path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
            // Segue atalhos: a pessoa pode guardar os temas em outro lugar.
            let data = is_theme.then(|| fs::metadata(&path).ok()).flatten()?;
            data.is_file()
                .then(|| (path, data.len(), data.modified().ok()))
        })
        .collect();
    files.sort();
    Signature(files)
}
