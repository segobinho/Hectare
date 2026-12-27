//! Varre um volume NTFS pela MFT, a tabela que tem um registro por arquivo.
//!
//! Nada aqui sabe de onde os bytes vêm: de um disco de verdade ou de um disco
//! de teste em arquivo.

mod assemble;
mod pipeline;
mod reader;
mod sink;

#[cfg(windows)]
pub(crate) use assemble::ORPHANS;
pub(crate) use pipeline::Marks;
pub(crate) use reader::{Source, Table};
pub(crate) use sink::{FIRST_DIR, Leaf, Sink, TreeSink};

use crate::{Control, Issues, Operation};
use hectare_core::{Tree, TreeError};
use hectare_ntfs::{FileRef, NtfsError};
use std::io;
use thiserror::Error;

#[cfg(test)]
pub(crate) mod tests;

/// Registro da pasta raiz.
pub(crate) const ROOT: u64 = 5;

/// O que varrer, e como.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Request {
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
    #[error("quem recebe os itens não responde")]
    Sink(#[source] io::Error),
}

/// Lê a tabela inteira e entrega os itens. Devolve quantos registros não
/// puderam ser interpretados.
pub(crate) fn scan(
    source: &impl Source,
    table: &Table,
    request: &Request,
    control: &Control,
    sink: &mut impl Sink,
) -> Result<u64, MftError> {
    let read = pipeline::read(source, table, request, control)?;
    assemble::assemble(&read, table.records(), request, control, sink)?;
    Ok(read.damaged)
}

/// Termina a árvore e registra os problemas.
pub(crate) fn finish(sink: TreeSink<'_>, damaged: u64) -> Result<(Tree, Issues), MftError> {
    let target = sink.target();
    let mut issues = Issues::default();
    let error = io::Error::from(io::ErrorKind::InvalidData);
    for _ in 0..damaged {
        let path = || target.shown.join("$MFT");
        issues.add(path, Operation::ReadRecord, &error);
        target.control.add_issue();
    }
    Ok((sink.finish()?, issues))
}
