//! Inicia as threads e monta a árvore com o que elas leem.

use crate::{
    Control, Issues, ScanError,
    follow::{INTERVAL, Publisher, Target},
    options::MAX_THREADS,
    sys::{DirReader, Size, os_string},
    worker::{self, Depth, Job, Message, PART_BYTES, Shared},
};
use hectare_core::{ByteSize, Tree, TreeBuilder, TreeError};
use std::{
    path::{MAIN_SEPARATOR, Path},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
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

/// Varre `opened` e devolve a árvore, com `target.shown` como caminho da raiz.
pub(crate) fn walk<R: DirReader>(
    reader: &R,
    target: Target<'_>,
    opened: &Path,
    threads: usize,
) -> Result<(Tree, Issues), ScanError> {
    let mut builder = TreeBuilder::new(target.shown.as_os_str().as_encoded_bytes())?;
    if target.updatable {
        builder.remember_files();
    }
    let root = builder.root_dir();
    let start = Job::start(opened, root, target.ignored.start(), Depth::All);
    let issues = read(reader, &mut builder, target, None, vec![start], threads)?;
    if !R::LISTS_EXACT_SIZES {
        correct_shared_files(reader, &mut builder, threads, target.control);
    }
    Ok((builder.finish()?, issues))
}

/// Lê as pastas de `jobs` e o que estiver dentro delas. Tudo vai para
/// `builder`. Em uma atualização, `current` é a árvore atual.
pub(crate) fn read(
    reader: &impl DirReader,
    builder: &mut TreeBuilder,
    target: Target<'_>,
    current: Option<&Tree>,
    jobs: Vec<Job>,
    threads: usize,
) -> Result<Issues, ScanError> {
    let (shared, queues) = Shared::new(target, builder.dir_ids(), current, jobs, threads);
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
        let mut publisher = Publisher::new(target.control);
        receive(builder, &mut publisher, receiver).map_err(|error| {
            shared.abort();
            ScanError::Tree(error)
        })
    });
    received?;
    Ok(shared.into_result()?)
}

/// Um arquivo com o tamanho atual, ou `None` se ele não pôde ser aberto.
type Corrected = (usize, Option<Size>);

/// Pergunta o tamanho de cada arquivo com vários nomes que ainda não foi
/// conferido. Quem não puder ser aberto fica com o valor da lista.
pub(crate) fn correct_shared_files(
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
            corrected.push((index, reader.exact_size(&path).ok()));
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
fn receive(
    builder: &mut TreeBuilder,
    publisher: &mut Publisher<'_>,
    receiver: Receiver<Message>,
) -> Result<(), TreeError> {
    while let Some(message) = next(&receiver, builder, publisher) {
        match message {
            Message::Whole(batch) => builder.add(&batch)?,
            // Uma pasta enorme não aceita outra no meio.
            Message::Parts(parts) => {
                while let Some(part) = next(&parts, builder, publisher) {
                    builder.add(&part)?;
                }
            }
        }
    }
    Ok(())
}

/// Espera a próxima mensagem. Um disco lento não atrasa os retratos.
fn next<T>(
    receiver: &Receiver<T>,
    builder: &mut TreeBuilder,
    publisher: &mut Publisher<'_>,
) -> Option<T> {
    loop {
        publisher.offer(builder);
        match receiver.recv_timeout(INTERVAL) {
            Ok(message) => return Some(message),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return None,
        }
    }
}
