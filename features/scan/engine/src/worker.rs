//! O trabalho de cada thread: ler pastas e dividir as subpastas.

use crate::{
    Control, Issues, Operation,
    follow::Target,
    ignored::{Decision, Ignored, Spot},
    sys::{self, DirReader, Found, LeafKind, Links},
};
use crossbeam_deque::{Injector, Steal, Stealer, Worker as Queue};
use hectare_core::{Batch, ByteSize, DirId, DirIds, EntryKind, Item, NodeId, Tree, TreeError};
use std::{
    collections::HashSet,
    ffi::OsString,
    io,
    ops::ControlFlow,
    path::Path,
    sync::{
        Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    time::Duration,
};

#[cfg(test)]
mod tests;

/// Tamanho a partir do qual uma pasta é entregue em partes.
pub(crate) const PART_BYTES: usize = 128 << 10;

/// Quanto uma thread sem trabalho dorme antes de procurar de novo. É só uma
/// garantia: normalmente ela é acordada.
const NAP: Duration = Duration::from_millis(5);

/// O que as threads mandam para a dona da árvore.
#[derive(Debug)]
pub(crate) enum Message {
    /// Uma pasta inteira.
    Whole(Batch),
    /// Uma pasta enorme, que chega em partes por um canal só dela.
    Parts(Receiver<Batch>),
}

/// Uma pasta que falta ler. Guarda só o nome dela e divide o resto do caminho
/// com as vizinhas.
#[derive(Debug)]
pub(crate) struct Job {
    parent: Arc<Path>,
    name: OsString,
    dir: DirId,
    spot: Option<Spot>,
    depth: Depth,
}

/// Até onde ler a partir de uma pasta.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Depth {
    /// Tudo que está dentro dela.
    All,
    /// Só a lista dela e as subpastas que a árvore atual não tem. Traz a
    /// posição dela nessa árvore.
    Listing(NodeId),
}

impl Job {
    /// Uma pasta por onde a leitura começa.
    pub(crate) fn start(path: &Path, dir: DirId, spot: Option<Spot>, depth: Depth) -> Self {
        Self {
            parent: path.into(),
            name: OsString::new(),
            dir,
            spot,
            depth,
        }
    }

    fn path(&self) -> Arc<Path> {
        if self.name.is_empty() {
            return Arc::clone(&self.parent);
        }
        self.parent.join(&self.name).into()
    }
}

/// O que todas as threads usam.
#[derive(Debug)]
pub(crate) struct Shared<'a> {
    control: &'a Control,
    ignored: &'a Ignored,
    ids: DirIds,
    /// A árvore que está sendo atualizada, se não for uma leitura completa.
    current: Option<&'a Tree>,
    start: Injector<Job>,
    stealers: Vec<Stealer<Job>>,
    /// Pastas encontradas que ainda não terminaram de ser lidas.
    unfinished: AtomicUsize,
    aborted: AtomicBool,
    /// Limite da árvore que uma das threads encontrou.
    limit: OnceLock<TreeError>,
    issues: Mutex<Issues>,
    sleep: Mutex<()>,
    wake: Condvar,
}

impl<'a> Shared<'a> {
    /// Prepara `threads` filas, com as primeiras pastas à espera de quem chegar
    /// antes.
    pub(crate) fn new(
        target: Target<'a>,
        ids: DirIds,
        current: Option<&'a Tree>,
        jobs: Vec<Job>,
        threads: usize,
    ) -> (Self, Vec<Queue<Job>>) {
        // A última pasta encontrada é a próxima lida. Isso mantém a fila curta.
        let queues: Vec<_> = (0..threads).map(|_| Queue::new_lifo()).collect();
        let start = Injector::new();
        let unfinished = AtomicUsize::new(jobs.len());
        for job in jobs {
            start.push(job);
        }
        let shared = Self {
            control: target.control,
            ignored: target.ignored,
            ids,
            current,
            start,
            stealers: queues.iter().map(Queue::stealer).collect(),
            unfinished,
            aborted: AtomicBool::new(false),
            limit: OnceLock::new(),
            issues: Mutex::default(),
            sleep: Mutex::default(),
            wake: Condvar::new(),
        };
        (shared, queues)
    }

    /// Manda todas as threads pararem por causa de um erro.
    pub(crate) fn abort(&self) {
        self.aborted.store(true, Ordering::Relaxed);
        self.wake.notify_all();
    }

    /// Para tudo por causa de um limite da árvore. Vale o primeiro.
    fn stop_at(&self, limit: TreeError) {
        _ = self.limit.set(limit);
        self.abort();
    }

    /// Entrega os problemas, ou o limite que interrompeu a varredura.
    pub(crate) fn into_result(self) -> Result<Issues, TreeError> {
        if let Some(limit) = self.limit.into_inner() {
            return Err(limit);
        }
        let issues = self.issues.into_inner();
        Ok(issues.unwrap_or_else(PoisonError::into_inner))
    }

    fn must_stop(&self) -> bool {
        self.aborted.load(Ordering::Relaxed) || self.control.is_cancelled()
    }

    /// Próxima pasta: da própria fila, da raiz ou de outra thread. Dorme se
    /// não houver nenhuma e devolve `None` quando tudo terminou.
    fn next(&self, queue: &Queue<Job>) -> Option<Job> {
        loop {
            if self.must_stop() {
                return None;
            }
            if let Some(job) = queue.pop().or_else(|| self.steal(queue)) {
                return Some(job);
            }
            let guard = lock(&self.sleep);
            if self.unfinished.load(Ordering::Acquire) == 0 {
                return None;
            }
            drop(self.wake.wait_timeout(guard, NAP));
        }
    }

    fn steal(&self, queue: &Queue<Job>) -> Option<Job> {
        loop {
            let attempts = std::iter::once_with(|| self.start.steal()).chain(
                self.stealers
                    .iter()
                    .map(|other| other.steal_batch_and_pop(queue)),
            );
            match attempts.collect::<Steal<Job>>() {
                Steal::Success(job) => return Some(job),
                Steal::Empty => return None,
                Steal::Retry => {}
            }
        }
    }

    fn report(
        &self,
        dir: &Path,
        name: Option<&[u8]>,
        operation: Operation,
        error: &io::Error,
    ) -> bool {
        let path = || {
            let dir = sys::path::for_people(dir);
            name.map_or(dir.clone(), |name| dir.join(sys::os_string(name)))
        };
        let real = lock(&self.issues).add(path, operation, error);
        if real {
            self.control.add_issue();
        }
        real
    }
}

/// Avisa que uma pasta terminou, mesmo que a leitura dela entre em pânico.
/// Sem isso, as outras threads esperariam para sempre.
struct Finished<'a, 'b>(&'a Shared<'b>);

impl Drop for Finished<'_, '_> {
    fn drop(&mut self) {
        if self.0.unfinished.fetch_sub(1, Ordering::AcqRel) == 1 {
            self.0.wake.notify_all();
        }
    }
}

/// Lê pastas até não sobrar nenhuma, até o cancelamento ou até um erro.
pub(crate) fn run<R: DirReader>(
    reader: &R,
    shared: &Shared<'_>,
    queue: &Queue<Job>,
    sender: &SyncSender<Message>,
) {
    let mut buffer = R::Buffer::default();
    while let Some(job) = shared.next(queue) {
        let _finished = Finished(shared);
        let path = job.path();
        shared.control.enter(&path);
        let mut listing = Listing::new(shared, queue, sender, &path, &job);
        if let Err(error) = reader.read(&path, &mut buffer, &mut |found| listing.receive(found)) {
            listing.failed = true;
            if shared.report(&path, None, Operation::ListDir, &error) {
                listing.batch.mark_incomplete();
            }
        }
        // Se o canal fechou, a dona da árvore já mandou parar.
        _ = listing.finish();
    }
}

/// O canal foi fechado, porque a árvore recusou um lote.
struct Closed;

/// Uma pasta sendo lida.
struct Listing<'a> {
    shared: &'a Shared<'a>,
    queue: &'a Queue<Job>,
    sender: &'a SyncSender<Message>,
    path: &'a Arc<Path>,
    batch: Batch,
    /// Subpastas do lote atual. Só são liberadas depois que ele é enviado,
    /// para que a pasta-mãe chegue antes à árvore.
    subdirs: Vec<Job>,
    parts: Option<SyncSender<Batch>>,
    dir: DirId,
    spot: Option<Spot>,
    /// Subpastas que a árvore atual já tem. Sem valor, todas são lidas.
    known: Option<HashSet<&'a [u8]>>,
    /// A lista da pasta não veio, ou não veio até o fim.
    failed: bool,
    items: u64,
    disk: u64,
}

impl<'a> Listing<'a> {
    fn new(
        shared: &'a Shared<'a>,
        queue: &'a Queue<Job>,
        sender: &'a SyncSender<Message>,
        path: &'a Arc<Path>,
        job: &Job,
    ) -> Self {
        let known = match (shared.current, job.depth) {
            (Some(tree), Depth::Listing(folder)) => {
                let dirs = tree.children(folder);
                let dirs = dirs.filter(|entry| entry.kind() == EntryKind::Dir);
                Some(dirs.map(|entry| entry.name()).collect())
            }
            _ => None,
        };
        Self {
            shared,
            queue,
            sender,
            path,
            batch: Batch::new(job.dir),
            subdirs: Vec::new(),
            parts: None,
            dir: job.dir,
            spot: job.spot,
            known,
            failed: false,
            items: 0,
            disk: 0,
        }
    }

    fn receive(&mut self, found: Found<'_>) -> ControlFlow<()> {
        if self.shared.must_stop() {
            self.batch.mark_incomplete();
            return ControlFlow::Break(());
        }
        match self.add(found) {
            Ok(()) => {}
            // Um nome que a árvore não aceita não impede ler os outros.
            Err(TreeError::EmptyName | TreeError::NameTooLong(_)) => self.batch.mark_incomplete(),
            Err(limit) => {
                self.shared.stop_at(limit);
                return ControlFlow::Break(());
            }
        }
        if self.batch.bytes() >= PART_BYTES && self.send_part().is_err() {
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }

    fn add(&mut self, found: Found<'_>) -> Result<(), TreeError> {
        match found {
            Found::Dir { name } => {
                let dir = self.shared.ids.next()?;
                match self.shared.ignored.decide(self.spot, name) {
                    Decision::Skip => self.batch.push(name, Item::ignored_dir(dir))?,
                    Decision::Read(spot) => {
                        // Em uma atualização, a subpasta que não puder ser
                        // aberta continua com o que tinha.
                        let item = match self.shared.current {
                            Some(_) => Item::same_dir(dir),
                            None => Item::dir(dir),
                        };
                        self.batch.push(name, item)?;
                        let is_known = |known: &HashSet<_>| known.contains(name);
                        if !self.known.as_ref().is_some_and(is_known) {
                            self.subdirs.push(Job {
                                parent: Arc::clone(self.path),
                                name: sys::os_string(name),
                                dir,
                                spot,
                                depth: Depth::All,
                            });
                        }
                    }
                }
                self.items += 1;
            }
            Found::Leaf { name, leaf } => {
                let sizes = (
                    ByteSize::new(leaf.size.disk),
                    ByteSize::new(leaf.size.logical),
                );
                let item = match leaf.kind {
                    LeafKind::File => Item::file(sizes.0, sizes.1),
                    LeafKind::Link => Item::link(sizes.0, sizes.1),
                    LeafKind::Other => Item::other(),
                };
                let item = item
                    .with_modified(leaf.modified)
                    .with_attributes(leaf.attributes);
                let item = match leaf.links {
                    Links::Unknown => item,
                    Links::Single(key) => item.with_single_key(key),
                    Links::Shared(key) => item.with_key(key),
                    Links::Unsure(key) => item.with_unsure_key(key),
                };
                self.batch.push(name, item)?;
                self.items += 1;
                self.disk = self.disk.saturating_add(leaf.size.disk);
            }
            Found::Problem { name, error } => {
                self.failed |= name.is_none();
                if self
                    .shared
                    .report(self.path, name, Operation::ReadItem, &error)
                {
                    self.batch.mark_incomplete();
                }
            }
        }
        Ok(())
    }

    /// Envia o que já foi lido e continua na mesma pasta.
    fn send_part(&mut self) -> Result<(), Closed> {
        let mut part = std::mem::replace(&mut self.batch, Batch::new(self.dir));
        part.mark_continues();
        let parts = match self.parts.take() {
            Some(parts) => parts,
            None => {
                let (parts, receiver) = mpsc::sync_channel(1);
                let message = Message::Parts(receiver);
                self.sender.send(message).map_err(|_| Closed)?;
                parts
            }
        };
        parts.send(part).map_err(|_| Closed)?;
        self.parts = Some(parts);
        self.release();
        Ok(())
    }

    /// Envia o fim da pasta.
    fn finish(mut self) -> Result<(), Closed> {
        // Em uma atualização, uma lista pela metade é pior que a antiga. Se
        // uma parte já foi, só resta marcar a pasta como incompleta.
        if self.failed && self.shared.current.is_some() && self.parts.is_none() {
            return Ok(());
        }
        let batch = std::mem::replace(&mut self.batch, Batch::new(self.dir));
        match self.parts.take() {
            Some(parts) => parts.send(batch).map_err(|_| Closed)?,
            None => self
                .sender
                .send(Message::Whole(batch))
                .map_err(|_| Closed)?,
        }
        self.release();
        Ok(())
    }

    /// Libera as subpastas já enviadas e atualiza o progresso.
    fn release(&mut self) {
        let shared = self.shared;
        shared.control.add_items(self.items, self.disk);
        (self.items, self.disk) = (0, 0);
        if self.subdirs.is_empty() {
            return;
        }
        // Antes de entrar na fila, para que a conta nunca chegue a zero cedo.
        shared
            .unfinished
            .fetch_add(self.subdirs.len(), Ordering::Relaxed);
        for job in self.subdirs.drain(..) {
            self.queue.push(job);
        }
        shared.wake.notify_all();
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
