//! Leitura de uma pasta em cada sistema.

#[cfg(any(windows, test, fuzzing))]
pub(crate) mod attributes;
pub(crate) mod path;
pub(crate) mod portable;

#[cfg(target_os = "linux")]
pub(crate) mod linux;
#[cfg(windows)]
pub(crate) mod windows;
#[cfg(any(windows, test, fuzzing))]
pub(crate) mod wtf8;

use crate::Estimates;
use hectare_core::{Attributes, FileKey, Timestamp};
use std::{ffi::OsString, io, ops::ControlFlow, path::Path};

/// Lê uma pasta por vez. É usado por várias threads ao mesmo tempo.
pub(crate) trait DirReader: Sync {
    /// Memória que cada thread reaproveita entre uma pasta e outra.
    type Buffer: Default;

    /// Chama `visit` para cada item de `dir`, até o fim ou até que ela peça
    /// para parar.
    ///
    /// Só falha se a pasta não puder ser aberta.
    fn read(&self, dir: &Path, buffer: &mut Self::Buffer, visit: &mut Visit<'_>) -> io::Result<()>;

    /// Tamanho atual de um arquivo que apareceu com vários nomes. `None` se a
    /// lista da pasta já traz o valor certo.
    fn exact_size(&self, _path: &Path) -> Option<io::Result<Size>> {
        None
    }

    /// O que este leitor não informa com exatidão.
    fn estimates(&self) -> Estimates;
}

/// Quem recebe os itens de uma pasta.
pub(crate) type Visit<'a> = dyn FnMut(Found<'_>) -> ControlFlow<()> + 'a;

/// O que foi encontrado em uma pasta.
///
/// Os nomes têm o formato de [`std::ffi::OsStr::as_encoded_bytes`].
#[derive(Debug)]
pub(crate) enum Found<'a> {
    /// Uma subpasta que deve ser lida.
    Dir { name: &'a [u8] },
    /// Qualquer outro item.
    Leaf { name: &'a [u8], leaf: Leaf },
    /// Um item que não pôde ser lido. O nome falta quando a própria lista
    /// falhou.
    Problem {
        name: Option<&'a [u8]>,
        error: io::Error,
    },
}

/// Dados de um item em que a varredura não entra.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Leaf {
    pub(crate) kind: LeafKind,
    pub(crate) size: Size,
    pub(crate) modified: Option<Timestamp>,
    pub(crate) links: Links,
    pub(crate) attributes: Attributes,
}

/// Espaço no disco e tamanho do conteúdo, em bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Size {
    pub(crate) disk: u64,
    pub(crate) logical: u64,
}

/// Tipo de um item em que a varredura não entra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LeafKind {
    File,
    /// Link simbólico, junção ou outro volume.
    Link,
    Other,
}

/// O que o sistema disse sobre os outros nomes de um arquivo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Links {
    /// Não há outros, ou não é possível saber.
    Single,
    /// Há outros.
    #[cfg_attr(windows, allow(dead_code, reason = "o Windows não informa"))]
    Shared(FileKey),
    /// Pode haver outros.
    #[cfg_attr(not(windows), allow(dead_code, reason = "só o Windows precisa"))]
    Unsure(FileKey),
}

/// Refaz um nome guardado com [`std::ffi::OsStr::as_encoded_bytes`].
#[cfg(unix)]
pub(crate) fn os_string(name: &[u8]) -> OsString {
    use std::os::unix::ffi::OsStringExt;
    OsString::from_vec(name.to_vec())
}

/// Refaz um nome guardado com [`std::ffi::OsStr::as_encoded_bytes`].
#[cfg(windows)]
pub(crate) fn os_string(name: &[u8]) -> OsString {
    use std::os::windows::ffi::OsStringExt;
    OsString::from_wide(&wtf8::decode(name))
}
