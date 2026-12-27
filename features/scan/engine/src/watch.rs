//! Recebe os avisos do sistema sobre mudanças em uma pasta.
//!
//! Um aviso só diz onde olhar. O valor vem sempre de uma leitura nova, feita
//! por [`rescan`](crate::rescan). Por isso os avisos podem ser juntados, e um
//! aviso repetido não faz diferença.

use crate::{Changes, sys};
use hectare_core::ItemPath;
use notify::{
    Config, Event, EventHandler, EventKind, EventKindMask, RecommendedWatcher, RecursiveMode,
    Watcher,
    event::{CreateKind, ModifyKind, RenameMode},
};
use std::{
    collections::BTreeSet,
    fs, io,
    ops::Bound,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use thiserror::Error;

#[cfg(test)]
mod tests;

/// Acompanha uma pasta enquanto existir.
///
/// No Linux, só as pastas de [`Watch::show`] são acompanhadas, porque o sistema
/// limita quantas podem ser. Nos outros, tudo que está dentro da raiz.
#[derive(Debug)]
pub struct Watch {
    anchor: Anchor,
    waiting: Arc<Mutex<Waiting>>,
    watcher: RecommendedWatcher,
    /// Pastas acompanhadas uma por uma.
    shown: BTreeSet<ItemPath>,
}

/// O lugar em que uma pasta estava quando começou a ser acompanhada.
#[derive(Clone, Debug)]
pub struct Anchor {
    root: PathBuf,
    identity: sys::Identity,
}

impl Anchor {
    /// Se o caminho ainda leva à mesma pasta.
    ///
    /// O sistema continua avisando sobre uma pasta que mudou de nome, e outra
    /// pode ocupar o lugar dela. Pode demorar em um disco que não responde.
    #[must_use]
    pub fn is_in_place(&self) -> bool {
        sys::identity(&self.root).is_ok_and(|identity| identity == self.identity)
    }
}

/// Por que uma pasta não pode ser acompanhada.
#[derive(Debug, Error)]
pub enum WatchError {
    /// A pasta não pôde ser aberta.
    #[error("a pasta não pôde ser aberta")]
    Root(#[from] io::Error),
    /// O sistema não aceitou o pedido.
    #[error("o sistema não avisa sobre mudanças nesta pasta")]
    Unsupported(#[from] notify::Error),
}

/// O que foi avisado desde a última vez.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notices {
    /// Onde olhar.
    pub changes: Changes,
    /// Algum aviso se perdeu, ou foram mudanças demais. Só uma leitura
    /// completa volta a deixar a árvore em dia.
    pub lost: bool,
    /// O sistema parou de avisar, em geral porque a pasta ou o disco sumiu.
    pub stopped: bool,
}

impl Watch {
    /// Se tudo que está dentro da raiz é acompanhado, e não só o que foi pedido
    /// em [`Self::show`].
    pub const COVERS_EVERYTHING: bool = !cfg!(target_os = "linux");

    /// Começa a acompanhar `root`.
    ///
    /// Chame antes da varredura. Assim, o que mudar durante ela também é
    /// avisado.
    ///
    /// # Errors
    ///
    /// Falha se a pasta não puder ser aberta ou se o sistema não avisar sobre
    /// mudanças nela, como em alguns discos de rede.
    pub fn new(root: &Path) -> Result<Self, WatchError> {
        let root = sys::path::for_system(&std::path::absolute(root)?);
        let identity = sys::identity(&root)?;
        let waiting = Arc::new(Mutex::new(Waiting::new(root.clone())));
        let config = Config::default().with_event_kinds(EventKindMask::CORE);
        let mut watcher = RecommendedWatcher::new(Receiver(Arc::clone(&waiting)), config)?;
        let mode = if Self::COVERS_EVERYTHING {
            RecursiveMode::Recursive
        } else {
            RecursiveMode::NonRecursive
        };
        watcher.watch(&root, mode)?;
        Ok(Self {
            anchor: Anchor { root, identity },
            waiting,
            watcher,
            shown: BTreeSet::from([ItemPath::root()]),
        })
    }

    /// Informa as pastas que estão na tela. As que não eram acompanhadas entram
    /// na lista do que reler, porque podem ter mudado antes.
    ///
    /// Só faz diferença onde [`Self::COVERS_EVERYTHING`] é falso.
    pub fn show(&mut self, folders: impl IntoIterator<Item = ItemPath>) {
        if Self::COVERS_EVERYTHING {
            return;
        }
        let mut wanted: BTreeSet<_> = folders.into_iter().collect();
        wanted.insert(ItemPath::root());
        for left in self.shown.difference(&wanted) {
            // Uma pasta que sumiu já deixou de ser acompanhada.
            _ = self.watcher.unwatch(self.place(left).as_path());
        }
        let new: Vec<_> = wanted.difference(&self.shown).cloned().collect();
        for folder in new {
            let place = self.place(&folder);
            let watched = self.watcher.watch(&place, RecursiveMode::NonRecursive);
            if watched.is_err() {
                // O limite do sistema acabou, ou a pasta sumiu ou é fechada.
                // Ela é tentada de novo na próxima vez.
                wanted.remove(&folder);
            }
            lock(&self.waiting).list(folder);
        }
        self.shown = wanted;
    }

    /// O que foi avisado desde a última vez.
    #[must_use]
    pub fn take(&self) -> Notices {
        let mut waiting = lock(&self.waiting);
        // A perda e a parada continuam valendo até a próxima leitura completa.
        let notices = Notices {
            lost: waiting.notices.lost,
            stopped: waiting.notices.stopped,
            changes: Changes::default(),
        };
        std::mem::replace(&mut waiting.notices, notices)
    }

    /// Se há algo em [`Self::take`].
    #[must_use]
    pub fn has_notices(&self) -> bool {
        lock(&self.waiting).notices != Notices::default()
    }

    /// Para conferir se a pasta continua no lugar.
    #[must_use]
    pub const fn anchor(&self) -> &Anchor {
        &self.anchor
    }

    fn place(&self, folder: &ItemPath) -> PathBuf {
        let mut place = self.anchor.root.clone();
        place.extend(folder.names().map(sys::os_string));
        place
    }
}

/// O que ainda não foi entregue.
#[derive(Debug)]
struct Waiting {
    root: PathBuf,
    notices: Notices,
}

struct Receiver(Arc<Mutex<Waiting>>);

impl EventHandler for Receiver {
    fn handle_event(&mut self, event: notify::Result<Event>) {
        let mut waiting = lock(&self.0);
        match event {
            Ok(event) if event.need_rescan() => waiting.lose(),
            Ok(event) => waiting.receive(&event),
            // Depois de um erro não há garantia de que os avisos continuem.
            Err(_) => waiting.notices.stopped = true,
        }
    }
}

impl Waiting {
    fn new(root: PathBuf) -> Self {
        Self {
            root,
            notices: Notices::default(),
        }
    }

    /// Desiste de acompanhar pasta por pasta.
    fn lose(&mut self) {
        self.notices.lost = true;
        self.notices.changes = Changes::default();
    }

    fn receive(&mut self, event: &Event) {
        let mut paths = event.paths.iter();
        match event.kind {
            EventKind::Create(kind) => {
                for path in paths {
                    self.arrived(path, kind != CreateKind::File);
                }
            }
            EventKind::Modify(ModifyKind::Name(RenameMode::To)) => {
                for path in paths {
                    self.arrived(path, is_dir(path));
                }
            }
            EventKind::Modify(ModifyKind::Name(RenameMode::Both)) => {
                if let Some(from) = paths.next() {
                    self.left(from);
                }
                for path in paths {
                    self.arrived(path, is_dir(path));
                }
            }
            EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_)) => {
                for path in paths {
                    self.left(path);
                }
            }
            _ => {
                for path in paths {
                    self.changed(path);
                }
            }
        }
    }

    /// Algo passou a existir com este nome.
    fn arrived(&mut self, path: &Path, may_be_dir: bool) {
        let Some(item) = self.item(path) else { return };
        let Some(folder) = item.parent() else { return };
        self.list(folder);
        // Pode ser outra pasta no lugar de uma que a árvore já tem.
        if may_be_dir {
            self.read(item);
        }
    }

    /// O que tinha este nome saiu daqui.
    fn left(&mut self, path: &Path) {
        let Some(item) = self.item(path) else { return };
        match item.parent() {
            Some(folder) => self.list(folder),
            None => self.notices.stopped = true,
        }
    }

    fn changed(&mut self, path: &Path) {
        let Some(item) = self.item(path) else { return };
        // Uma pasta também "muda" quando algo dentro dela muda, e esse outro
        // aviso já chegou. Nada do que ela tem de próprio aparece na árvore.
        if let Some(folder) = item.parent()
            && !self.notices.changes.listings.contains(&item)
        {
            self.list(folder);
        }
    }

    /// Pede para reler a lista de uma pasta.
    fn list(&mut self, folder: ItemPath) {
        if !self.notices.lost && !self.is_covered(&folder) {
            self.notices.changes.listings.insert(folder);
            self.check_limit();
        }
    }

    /// Pede para ler uma pasta até o fim.
    fn read(&mut self, folder: ItemPath) {
        if self.notices.lost || self.is_covered(&folder) {
            return;
        }
        let changes = &mut self.notices.changes;
        for waiting in [&mut changes.listings, &mut changes.folders] {
            let after = waiting.range((Bound::Included(&folder), Bound::Unbounded));
            let inside = after.take_while(|other| other.is_within(&folder));
            for other in inside.cloned().collect::<Vec<_>>() {
                waiting.remove(&other);
            }
        }
        changes.folders.insert(folder);
        self.check_limit();
    }

    /// Se a pasta está em uma que já será lida até o fim. Nenhuma delas está
    /// dentro de outra, então basta olhar a anterior.
    fn is_covered(&self, folder: &ItemPath) -> bool {
        let mut before = self.notices.changes.folders.range(..=folder);
        before
            .next_back()
            .is_some_and(|other| folder.is_within(other))
    }

    fn check_limit(&mut self) {
        if self.notices.changes.len() > Changes::LIMIT {
            self.lose();
        }
    }

    fn item(&self, path: &Path) -> Option<ItemPath> {
        let inside = path.strip_prefix(&self.root).ok()?;
        Some(inside.iter().map(|name| name.as_encoded_bytes()).collect())
    }
}

fn is_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir())
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
