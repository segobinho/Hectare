//! A Lixeira do Windows.
//!
//! Todo o `unsafe` deste crate fica aqui, atrás de [`Bin`].

#![allow(unsafe_code, reason = "o Windows só oferece a Lixeira assim")]

use crate::Reason;
use std::{
    marker::PhantomData,
    os::windows::ffi::OsStrExt as _,
    path::{Component, Path, Prefix},
};
use windows::{
    Win32::{
        Foundation::{
            ERROR_ACCESS_DENIED, ERROR_FILENAME_EXCED_RANGE, ERROR_LOCK_VIOLATION,
            ERROR_SHARING_VIOLATION,
        },
        System::Com::{
            COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
        },
        UI::Shell::{
            BHID_Transfer, COPYENGINE_E_ACCESS_DENIED_SRC, COPYENGINE_E_PATH_TOO_DEEP_SRC,
            COPYENGINE_E_RECYCLE_BIN_NOT_FOUND, COPYENGINE_E_RECYCLE_FORCE_NUKE,
            COPYENGINE_E_RECYCLE_PATH_TOO_LONG, COPYENGINE_E_RECYCLE_SIZE_TOO_BIG,
            COPYENGINE_E_REQUIRES_ELEVATION, COPYENGINE_E_SHARING_VIOLATION_SRC,
            FOLDERID_RecycleBinFolder, IShellItem, ITransferSource, KF_FLAG_DEFAULT,
            SHCreateItemFromParsingName, SHGetKnownFolderItem, TSF_NORMAL,
        },
    },
    core::{Error, HRESULT, PCWSTR},
};

/// A Lixeira aberta. Vale só para a thread que a abriu.
pub(crate) struct Bin {
    /// É `None` se o Windows não a entregou. Então nada vai para ela.
    folder: Option<IShellItem>,
    has_com: bool,
    /// Impede que saia da thread.
    _thread: PhantomData<*const ()>,
}

impl Bin {
    pub(crate) fn open() -> Self {
        // SAFETY: a chamada não recebe ponteiros. `Drop` desfaz a que deu certo,
        // na mesma thread, porque `Bin` não sai dela.
        let started =
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        let has_com = started.is_ok();
        let folder = has_com.then(|| {
            // SAFETY: o identificador é uma constante do Windows, e o resultado
            // é contado pelo próprio tipo.
            unsafe { SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None) }
        });
        Self {
            folder: folder.and_then(Result::ok),
            has_com,
            _thread: PhantomData,
        }
    }

    /// Leva um item para a Lixeira. Se não der, ele fica onde está.
    ///
    /// Usa `RecycleItem`, que só recicla. `IFileOperation::DeleteItem`, a
    /// função mais comum, exclui de vez o que não cabe na Lixeira.
    pub(crate) fn take(&self, path: &Path) -> Result<(), Reason> {
        let bin = self.folder.as_ref().ok_or(Reason::NoTrash)?;
        let path = shell_path(path).ok_or(Reason::BadNameForTrash)?;
        self.recycle(bin, &path).map_err(|error| reason(&error))
    }

    fn recycle(&self, bin: &IShellItem, path: &[u16]) -> Result<(), Error> {
        // SAFETY: `path` termina em zero e vive até o fim da função. Os objetos
        // são criados e usados nesta thread, onde o COM está ligado.
        unsafe {
            let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None)?;
            let source: ITransferSource = item.GetParent()?.BindToHandler(None, &BHID_Transfer)?;
            source
                .RecycleItem(&item, bin, TSF_NORMAL.0 as u32)
                .map(drop)
        }
    }
}

impl Drop for Bin {
    fn drop(&mut self) {
        // Os objetos precisam sair antes do COM.
        self.folder = None;
        if self.has_com {
            // SAFETY: desfaz a chamada de `open`, na mesma thread.
            unsafe { CoUninitialize() };
        }
    }
}

/// O caminho na forma que o Explorador entende, terminado em zero.
///
/// Devolve `None` se essa forma puder levar a outro item: o Explorador tira o
/// ponto e o espaço do fim de um nome e trata alguns nomes como dispositivos.
fn shell_path(path: &Path) -> Option<Vec<u16>> {
    let mut parts = path.components();
    let Component::Prefix(prefix) = parts.next()? else {
        return None;
    };
    let mut plain = match prefix.kind() {
        Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => format!("{}:", letter as char),
        Prefix::UNC(host, share) | Prefix::VerbatimUNC(host, share) => {
            format!(r"\\{}\{}", host.to_str()?, share.to_str()?)
        }
        _ => return None,
    };
    for part in parts {
        match part {
            Component::RootDir => {}
            Component::Normal(name) => {
                let name = name.to_str().filter(|name| is_safe_name(name))?;
                plain.push('\\');
                plain.push_str(name);
            }
            _ => return None,
        }
    }
    let wide = Path::new(&plain).as_os_str().encode_wide();
    Some(wide.chain([0]).collect())
}

fn is_safe_name(name: &str) -> bool {
    const DEVICES: [&str; 6] = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];
    let stem = name.split('.').next().unwrap_or_default().trim_end();
    let stem = stem.to_uppercase();
    let is_port = ["COM", "LPT"].iter().any(|port| {
        let number = stem.strip_prefix(port);
        number.is_some_and(|number| number.chars().count() == 1)
    });
    let is_special =
        |c: char| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '|' | '?' | '*');
    !name.ends_with(['.', ' '])
        && !name.contains(is_special)
        && !is_port
        && !DEVICES.contains(&&*stem)
}

fn reason(error: &Error) -> Reason {
    let code = error.code();
    let is = |codes: &[HRESULT]| codes.contains(&code);
    if is(&[COPYENGINE_E_RECYCLE_SIZE_TOO_BIG]) {
        Reason::TooBigForTrash
    } else if is(&[
        COPYENGINE_E_RECYCLE_FORCE_NUKE,
        COPYENGINE_E_RECYCLE_BIN_NOT_FOUND,
    ]) {
        Reason::NoTrash
    } else if is(&[
        COPYENGINE_E_RECYCLE_PATH_TOO_LONG,
        COPYENGINE_E_PATH_TOO_DEEP_SRC,
        ERROR_FILENAME_EXCED_RANGE.to_hresult(),
    ]) {
        Reason::BadNameForTrash
    } else if is(&[
        COPYENGINE_E_SHARING_VIOLATION_SRC,
        ERROR_SHARING_VIOLATION.to_hresult(),
        ERROR_LOCK_VIOLATION.to_hresult(),
    ]) {
        Reason::InUse
    } else if is(&[
        COPYENGINE_E_ACCESS_DENIED_SRC,
        COPYENGINE_E_REQUIRES_ELEVATION,
        ERROR_ACCESS_DENIED.to_hresult(),
    ]) {
        Reason::Denied
    } else {
        Reason::Failed(code.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_unambiguous_paths_reach_the_explorer() {
        let plain = |path: &str| {
            let wide = shell_path(Path::new(path))?;
            Some(String::from_utf16_lossy(&wide[..wide.len() - 1]))
        };
        assert_eq!(plain(r"\\?\C:\a\b.txt").as_deref(), Some(r"C:\a\b.txt"));
        assert_eq!(plain(r"\\?\UNC\pc\d\b").as_deref(), Some(r"\\pc\d\b"));
        for bad in [
            r"\\?\C:\a\ponto.",
            r"\\?\C:\a\espaço ",
            r"\\?\C:\a\nul.txt",
            r"\\?\C:\a\com1",
            r"\\?\C:\a\lpt².x",
            r"\\?\C:\a.\b",
            r"a\b",
        ] {
            assert_eq!(plain(bad), None, "{bad}");
        }
        assert!(plain(r"\\?\C:\a\comida").is_some());
    }
}
