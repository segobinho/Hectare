//! Caminhos do jeito que o sistema aceita e do jeito que as pessoas leem.

use std::path::{Path, PathBuf};

/// Prepara um caminho absoluto para ser aberto.
///
/// No Windows, usa o formato `\\?\`, que aceita mais de 260 caracteres e nomes
/// como `nul` ou terminados em ponto. Nos outros sistemas, não muda nada.
#[cfg(windows)]
pub(crate) fn for_system(path: &Path) -> PathBuf {
    use std::{
        ffi::OsString,
        path::{Component, Prefix},
    };
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return path.to_path_buf();
    };
    let mut start = OsString::from(r"\\?\");
    match prefix.kind() {
        Prefix::Disk(_) => start.push(prefix.as_os_str()),
        Prefix::UNC(server, share) => {
            for part in [r"UNC\".as_ref(), server, r"\".as_ref(), share] {
                start.push(part);
            }
        }
        _ => return path.to_path_buf(),
    }
    rebuild(start, parts)
}

/// Desfaz [`for_system`].
#[cfg(windows)]
pub(crate) fn for_people(path: &Path) -> PathBuf {
    use std::{
        ffi::OsString,
        path::{Component, Prefix},
    };
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return path.to_path_buf();
    };
    let mut start = OsString::new();
    match prefix.kind() {
        Prefix::VerbatimDisk(letter) => start.push(format!("{}:", char::from(letter))),
        Prefix::VerbatimUNC(server, share) => {
            for part in [r"\\".as_ref(), server, r"\".as_ref(), share] {
                start.push(part);
            }
        }
        _ => return path.to_path_buf(),
    }
    rebuild(start, parts)
}

#[cfg(windows)]
fn rebuild(start: std::ffi::OsString, parts: std::path::Components<'_>) -> PathBuf {
    let mut path = start;
    // `PathBuf::push` trocaria nomes como `C:` e `..`, que aqui são comuns.
    for part in parts {
        match part {
            std::path::Component::RootDir => path.push(r"\"),
            part => {
                if !path.as_encoded_bytes().ends_with(br"\") {
                    path.push(r"\");
                }
                path.push(part.as_os_str());
            }
        }
    }
    path.into()
}

#[cfg(not(windows))]
pub(crate) fn for_system(path: &Path) -> PathBuf {
    path.to_path_buf()
}

#[cfg(not(windows))]
pub(crate) fn for_people(path: &Path) -> PathBuf {
    path.to_path_buf()
}

#[cfg(all(test, windows))]
mod tests {
    use super::{for_people, for_system};
    use std::path::Path;

    #[test]
    fn system_format_goes_and_comes_back() {
        for (people, system) in [
            (r"C:\", r"\\?\C:\"),
            (r"C:\a\fim.\nul", r"\\?\C:\a\fim.\nul"),
            (r"\\casa\fotos\", r"\\?\UNC\casa\fotos\"),
            (r"\\casa\fotos\2026", r"\\?\UNC\casa\fotos\2026"),
        ] {
            assert_eq!(for_system(Path::new(people)).as_os_str(), system);
            assert_eq!(for_people(Path::new(system)).as_os_str(), people);
        }
    }

    #[test]
    fn other_formats_stay_the_same() {
        for path in [r"\\?\C:\a", r"\\.\C:", r"a\b"] {
            assert_eq!(for_system(Path::new(path)).as_os_str(), path);
        }
        assert_eq!(for_people(Path::new(r"C:\a")).as_os_str(), r"C:\a");
    }
}
