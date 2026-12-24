//! Varre um volume NTFS pela MFT, a tabela que tem um registro por arquivo.
//!
//! Nada aqui sabe de onde os bytes vêm: de um disco de verdade ou de um disco
//! de teste em arquivo.

mod assemble;
mod pipeline;
mod reader;

pub(crate) use reader::{Source, Table};

use crate::{Control, Issues, Operation};
use hectare_core::{Tree, TreeBuilder, TreeError};
use hectare_ntfs::{FileRef, NtfsError};
use std::{io, path::Path};
use thiserror::Error;

#[cfg(test)]
mod tests;

/// Registro da pasta raiz.
pub(crate) const ROOT: u64 = 5;

/// O que varrer, e como.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Request<'a> {
    /// Caminho que aparece como raiz da árvore.
    pub(crate) shown: &'a Path,
    /// Pasta por onde começar. A raiz do volume é [`ROOT`].
    pub(crate) dir: FileRef,
    /// Ler um bloco por vez, na ordem do disco. É o melhor para HD.
    pub(crate) in_order: bool,
    pub(crate) threads: usize,
}

/// Motivo pelo qual a MFT não pôde ser usada.
#[derive(Debug, Error)]
pub(crate) enum MftError {
    #[error("o disco não pôde ser lido")]
    Read(#[from] io::Error),
    #[error(transparent)]
    Ntfs(#[from] NtfsError),
    #[error("a tabela de arquivos está inconsistente")]
    Inconsistent,
    #[error(transparent)]
    Tree(#[from] TreeError),
}

/// Árvore de uma varredura cancelada antes de achar a tabela: vazia e
/// marcada como incompleta.
#[cfg(any(windows, test))]
pub(crate) fn nothing(shown: &Path) -> Result<(Tree, Issues), MftError> {
    let builder = TreeBuilder::new(shown.as_os_str().as_encoded_bytes())?;
    Ok((builder.finish()?, Issues::default()))
}

/// Lê a tabela inteira e monta a árvore.
pub(crate) fn scan(
    source: &impl Source,
    table: &Table,
    request: &Request<'_>,
    control: &Control,
) -> Result<(Tree, Issues), MftError> {
    let read = pipeline::read(source, table, request, control)?;
    let tree = assemble::assemble(&read, table.records(), request, control)?;
    let mut issues = Issues::default();
    let error = io::Error::from(io::ErrorKind::InvalidData);
    for _ in 0..read.damaged {
        let path = || request.shown.join("$MFT");
        issues.add(path, Operation::ReadRecord, &error);
        control.add_issue();
    }
    Ok((tree, issues))
}
