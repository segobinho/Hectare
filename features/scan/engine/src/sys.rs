//! Leitura de uma pasta em cada sistema.

pub(crate) mod path;
pub(crate) mod portable;

use hectare_core::{FileKey, Timestamp};
use std::{ffi::OsStr, io, ops::ControlFlow, path::Path};

/// Lê uma pasta por vez. É usado por várias threads ao mesmo tempo.
pub(crate) trait DirReader: Sync {
    /// Chama `visit` para cada item de `dir`, até o fim ou até que ela peça
    /// para parar.
    ///
    /// Só falha se a pasta não puder ser aberta.
    fn read(&self, dir: &Path, visit: &mut Visit<'_>) -> io::Result<()>;
}

/// Quem recebe os itens de uma pasta.
pub(crate) type Visit<'a> = dyn FnMut(Found<'_>) -> ControlFlow<()> + 'a;

/// O que foi encontrado em uma pasta.
#[derive(Debug)]
pub(crate) enum Found<'a> {
    /// Uma subpasta que deve ser lida.
    Dir { name: &'a OsStr },
    /// Qualquer outro item.
    Leaf {
        name: &'a OsStr,
        kind: LeafKind,
        disk: u64,
        logical: u64,
        modified: Option<Timestamp>,
        key: Option<FileKey>,
    },
    /// Um item que não pôde ser lido. O nome falta quando a própria lista
    /// falhou.
    Problem {
        name: Option<&'a OsStr>,
        error: io::Error,
    },
}

/// Tipo de um item em que a varredura não entra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LeafKind {
    File,
    /// Link simbólico, junção ou outro volume.
    Link,
    Other,
}
