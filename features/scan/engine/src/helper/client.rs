//! Lado do Hectare, sem poder de administrador: recebe os itens e monta a
//! árvore.

use super::protocol::{Incoming, Reply, deliver};
use crate::{
    FallbackReason, Issues,
    follow::Target,
    mft::{self, TreeSink},
};
use hectare_core::Tree;
use std::io::{self, Read};

/// Recebe tudo que o auxiliar envia, depois da primeira mensagem.
///
/// Se a varredura foi cancelada e o auxiliar não terminou, fica com o que já
/// chegou.
pub(crate) fn receive(
    incoming: &mut Incoming<impl Read>,
    target: Target<'_>,
) -> Result<(Tree, Issues), FallbackReason> {
    let mut sink = TreeSink::new(target)?;
    loop {
        match incoming.reply() {
            Ok(Reply::Items(items)) => deliver(items, &mut sink)?,
            Ok(Reply::Progress { items, disk }) => target.control.set_items(items, disk),
            Ok(Reply::Done { damaged }) => {
                return Ok(mft::finish(sink, damaged)?);
            }
            Ok(Reply::Failed(reason)) => return Err(reason),
            Ok(Reply::Hello) => return Err(lost(&io::ErrorKind::InvalidData.into())),
            Err(_) if target.control.is_cancelled() => {
                return Ok((sink.finish_early()?, Issues::default()));
            }
            Err(error) => return Err(lost(&error)),
        }
    }
}

pub(crate) fn lost(error: &io::Error) -> FallbackReason {
    FallbackReason::Helper(error.raw_os_error())
}
