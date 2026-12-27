//! O que muda de um sistema para outro.
//!
//! [`Folder`] é uma pasta aberta, de um jeito que nunca segue um link no lugar
//! dela. Tudo que se lê ou se apaga passa por uma.

use hectare_core::Timestamp;
use std::ffi::OsString;

#[cfg(unix)]
#[path = "sys/unix.rs"]
mod platform;
#[cfg(windows)]
#[path = "sys/windows.rs"]
mod platform;
#[cfg(windows)]
pub(crate) mod recycle;

pub(crate) use platform::{Children, Folder, is_plain_name, is_volume_link};

/// O que é um item, para saber como apagá-lo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    File,
    Dir,
    /// Link para arquivo, ou qualquer link no Unix.
    Link,
    /// Link simbólico de pasta ou junção.
    DirLink,
    /// Outro disco montado dentro desta pasta.
    Mount,
}

impl Kind {
    pub(crate) const fn is_link(self) -> bool {
        matches!(self, Self::Link | Self::DirLink)
    }
}

/// O que se sabe de um item sem abrir o conteúdo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Facts {
    pub(crate) kind: Kind,
    pub(crate) size: u64,
    /// Momento da última mudança, na unidade do sistema. Só serve para
    /// comparar.
    pub(crate) modified: i128,
    /// O conteúdo está em um serviço de nuvem.
    pub(crate) is_cloud: bool,
    /// O sistema marcou o item como parte dele.
    pub(crate) is_system: bool,
}

impl Facts {
    /// Só o tipo, para quando o disco ainda não foi consultado.
    pub(crate) const fn guess(kind: Kind) -> Self {
        Self {
            kind,
            size: 0,
            modified: 0,
            is_cloud: false,
            is_system: false,
        }
    }
}

/// Um item dentro de uma pasta.
#[derive(Clone, Debug)]
pub(crate) struct Child {
    pub(crate) name: OsString,
    pub(crate) facts: Facts,
}

/// Identidade de um item. Dois arquivos nunca têm a mesma, mesmo com o mesmo
/// nome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Identity {
    pub(crate) volume: u64,
    pub(crate) index: u64,
    pub(crate) facts: Facts,
    /// Data em segundos, como a árvore guarda.
    pub(crate) seconds: Option<Timestamp>,
}

/// Quanto a pasta fica travada enquanto está aberta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hold {
    /// Nada, só leitura.
    Free,
    /// Ninguém pode trocá-la de lugar.
    Still,
    /// Ninguém pode trocá-la de lugar nem mudar o que ela é.
    Whole,
}
