//! Inicia as threads e monta a árvore com o que elas leem.

use crate::{
    Control, Issues, ScanError,
    options::MAX_THREADS,
    sys::{DirReader, Size, os_string},
    worker::{self, Message, PART_BYTES, Shared},
};
use hectare_core::{Batch, ByteSize, Tree, TreeBuilder, TreeError};
use std::{
    path::{MAIN_SEPARATOR, Path},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver},
    },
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
    correct_shared_files(reader, &mut builder, threads, control);
    Ok((builder.finish()?, issues))
}

/// Um arquivo com o tamanho atual, ou `None` se ele não pôde ser aberto.
type Corrected = (usize, Option<Size>);

/// Pergunta o tamanho de cada arquivo com vários nomes, se a lista das pastas
/// não for confiável. Quem não puder ser aberto fica com o valor da lista.
fn correct_shared_files(
    reader: &impl DirReader,
    builder: &mut TreeBuilder,
    threads: usize,
    control: &Control,
) {
    let files = builder.shared_files();
    let next = AtomicUsize::new(0);
    let shared = &*builder;
    let work = || {
        let mut corrected: Vec<Corrected> = Vec::new();
        while !control.is_cancelled() {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(file) = files.get(index) else { break };
            // O caminho da raiz não precisa ser o que foi aberto, porque
            // `for_system` chega ao mesmo.
            let path = os_string(&shared.path_of(file, MAIN_SEPARATOR as u8));
            let path = crate::sys::path::for_system(Path::new(&path));
            let Some(size) = reader.exact_size(&path) else {
                break;
            };
            corrected.push((index, size.ok()));
        }
        corrected
    };
    let corrected: Vec<Corrected> = thread::scope(|scope| {
        // Esta thread também trabalha, então a falta das outras só atrasa.
        let extra = (1..threads.min(files.len()))
            .filter_map(|_| thread::Builder::new().spawn_scoped(scope, work).ok())
            .collect::<Vec<_>>();
        let mut corrected = work();
        for thread in extra {
            match thread.join() {
                Ok(more) => corrected.extend(more),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        corrected
    });
    for (index, size) in corrected {
        if let Some(size) = size {
            let (disk, logical) = (ByteSize::new(size.disk), ByteSize::new(size.logical));
            builder.resize(&files[index], disk, logical);
        }
    }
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
