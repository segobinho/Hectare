//! Inicia as threads e monta a árvore com o que elas leem.

use crate::{
    Control, Issues, ScanError,
    options::MAX_THREADS,
    sys::DirReader,
    worker::{self, Message, PART_BYTES, Shared},
};
use hectare_core::{Batch, Tree, TreeBuilder, TreeError};
use std::{
    path::Path,
    sync::mpsc::{self, Receiver},
    thread,
};

#[cfg(test)]
mod tests;

/// Quantos lotes esperam pela árvore.
const QUEUE: usize = 32;

// Teto da memória extra: os lotes na fila e, em cada thread, um lote em
// montagem e uma parte à espera. Um lote reserva até o dobro do que usa.
const _: () = assert!((QUEUE + 2 * MAX_THREADS) * 2 * PART_BYTES <= 32 << 20);

/// Varre `opened` e devolve a árvore, com `shown` como caminho da raiz.
pub(crate) fn walk(
    reader: &impl DirReader,
    shown: &Path,
    opened: &Path,
    threads: usize,
    control: &Control,
) -> Result<(Tree, Issues), ScanError> {
    let mut builder = TreeBuilder::new(shown.as_os_str().as_encoded_bytes())?;
    let (shared, queues) = Shared::new(
        control,
        builder.dir_ids(),
        opened,
        builder.root_dir(),
        threads,
    );
    let (sender, receiver) = mpsc::sync_channel(QUEUE);

    // Esta thread é a dona da árvore. As outras só leem pastas.
    let received = thread::scope(|scope| {
        for queue in queues {
            let (shared, sender) = (&shared, sender.clone());
            let worker = move || worker::run(reader, shared, &queue, &sender);
            if let Err(error) = thread::Builder::new()
                .name("hectare-scan".into())
                .spawn_scoped(scope, worker)
            {
                shared.abort();
                return Err(ScanError::Threads(error));
            }
        }
        // Sem isto, o canal nunca se fecharia.
        drop(sender);
        receive(&mut builder, receiver).map_err(|error| {
            shared.abort();
            ScanError::Tree(error)
        })
    });
    received?;
    let issues = shared.into_result()?;
    Ok((builder.finish()?, issues))
}

/// Recebe tudo até as threads terminarem. Em caso de erro, fecha o canal, e
/// isso libera quem estiver esperando para enviar.
fn receive(builder: &mut TreeBuilder, receiver: Receiver<Message>) -> Result<(), TreeError> {
    for message in receiver {
        match message {
            Message::Whole(batch) => builder.add(&batch)?,
            Message::Parts(parts) => receive_parts(builder, &parts)?,
        }
    }
    Ok(())
}

/// Recebe uma pasta enorme sem aceitar outra no meio.
fn receive_parts(builder: &mut TreeBuilder, parts: &Receiver<Batch>) -> Result<(), TreeError> {
    for part in parts {
        builder.add(&part)?;
    }
    Ok(())
}
