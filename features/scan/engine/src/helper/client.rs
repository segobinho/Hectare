//! Lado do Hectare, sem poder de administrador: recebe os itens e monta a
//! árvore.

use super::protocol::{Incoming, Reply, deliver};
use crate::{
    Control, FallbackReason, Issues,
    mft::{self, TreeSink},
};
use hectare_core::Tree;
use std::{
    io::{self, Read},
    path::Path,
};

/// Recebe tudo que o auxiliar envia, depois da primeira mensagem.
///
/// Se a varredura foi cancelada e o auxiliar não terminou, fica com o que já
/// chegou.
pub(crate) fn receive(
    incoming: &mut Incoming<impl Read>,
    shown: &Path,
    control: &Control,
) -> Result<(Tree, Issues), FallbackReason> {
    let mut sink = TreeSink::new(shown)?;
    loop {
        match incoming.reply() {
            Ok(Reply::Items(items)) => deliver(items, &mut sink)?,
            Ok(Reply::Progress { items, disk }) => control.set_items(items, disk),
            Ok(Reply::Done { damaged }) => {
                return Ok(mft::finish(sink, damaged, shown, control)?);
            }
            Ok(Reply::Failed(reason)) => return Err(reason),
            Ok(Reply::Hello) => return Err(lost(&io::ErrorKind::InvalidData.into())),
            Err(_) if control.is_cancelled() => {
                return Ok((sink.finish_early()?, Issues::default()));
            }
            Err(error) => return Err(lost(&error)),
        }
    }
}

pub(crate) fn lost(error: &io::Error) -> FallbackReason {
    FallbackReason::Helper(error.raw_os_error())
}
