//! Progresso e cancelamento, compartilhados com quem mostra a varredura.

use crate::{UsedEngine, sys};
use hectare_core::{ByteSize, ItemPath, Preview};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
};

/// Acompanha e cancela uma varredura. Use um por varredura.
///
/// Todos os métodos podem ser chamados de outra thread, a qualquer momento.
#[derive(Debug, Default)]
pub struct Control {
    cancelled: AtomicBool,
    items: AtomicU64,
    disk: AtomicU64,
    issues: AtomicU64,
    current: Mutex<Option<Arc<Path>>>,
    engine: Mutex<Option<UsedEngine>>,
    followed: Mutex<Option<Arc<[ItemPath]>>>,
    outlined: Mutex<Option<ItemPath>>,
    preview: Mutex<Option<Arc<Preview>>>,
}

/// Retrato do andamento.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    /// Itens encontrados.
    pub items: u64,
    /// Espaço em disco encontrado. Um arquivo com vários nomes conta em cada
    /// um deles, então pode passar do total final.
    pub disk: ByteSize,
    /// Problemas encontrados.
    pub issues: u64,
    /// Uma das pastas que estão sendo lidas.
    pub current: Option<PathBuf>,
    /// Como a varredura está sendo feita. Sem valor enquanto isso não está
    /// decidido, como durante a pergunta do Windows sobre a permissão.
    pub engine: Option<UsedEngine>,
}

impl Control {
    /// Prepara o acompanhamento de uma varredura.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Pede que a varredura pare. O que já foi lido é preservado.
    ///
    /// Uma leitura presa no sistema, como a de um disco de rede que não
    /// responde, precisa terminar antes.
    pub fn cancel(&self) {
        self.cancelled.store(true, Relaxed);
    }

    /// Indica se o cancelamento foi pedido.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Relaxed)
    }

    /// Andamento neste momento.
    #[must_use]
    pub fn progress(&self) -> Progress {
        let current = lock(&self.current).clone();
        Progress {
            items: self.items.load(Relaxed),
            disk: ByteSize::new(self.disk.load(Relaxed)),
            issues: self.issues.load(Relaxed),
            current: current.map(|path| sys::path::for_people(&path)),
            engine: *lock(&self.engine),
        }
    }

    /// Pede retratos destas pastas durante a varredura. Pode ser chamado de
    /// novo a qualquer momento, com outras. Sem isto, nenhum é feito.
    pub fn follow(&self, folders: Vec<ItemPath>) {
        *lock(&self.followed) = Some(folders.into());
    }

    /// Pede que cada retrato traga também o resumo desta pasta, em vários
    /// níveis, para um gráfico.
    pub fn outline(&self, folder: ItemPath) {
        *lock(&self.outlined) = Some(folder);
    }

    /// O retrato mais novo.
    #[must_use]
    pub fn preview(&self) -> Option<Arc<Preview>> {
        lock(&self.preview).clone()
    }

    pub(crate) fn followed(&self) -> Option<Arc<[ItemPath]>> {
        lock(&self.followed).clone()
    }

    /// Pasta pedida em [`Self::outline`].
    #[must_use]
    pub fn outlined(&self) -> Option<ItemPath> {
        lock(&self.outlined).clone()
    }

    pub(crate) fn publish(&self, preview: Preview) {
        *lock(&self.preview) = Some(Arc::new(preview));
    }

    pub(crate) fn use_engine(&self, engine: UsedEngine) {
        *lock(&self.engine) = Some(engine);
    }

    pub(crate) fn add_items(&self, items: u64, disk: u64) {
        self.items.fetch_add(items, Relaxed);
        self.disk.fetch_add(disk, Relaxed);
    }

    /// Informa o que outro processo já contou.
    #[cfg(any(windows, test, fuzzing))]
    pub(crate) fn set_items(&self, items: u64, disk: u64) {
        self.items.store(items, Relaxed);
        self.disk.store(disk, Relaxed);
    }

    /// Esquece o que já foi contado, porque a varredura vai recomeçar.
    #[cfg(windows)]
    pub(crate) fn restart(&self) {
        for count in [&self.items, &self.disk, &self.issues] {
            count.store(0, Relaxed);
        }
        *lock(&self.preview) = None;
        *lock(&self.engine) = None;
    }

    pub(crate) fn add_issue(&self) {
        self.issues.fetch_add(1, Relaxed);
    }

    /// Informa a pasta atual. Se outra thread estiver informando a dela, não
    /// espera: basta mostrar uma.
    pub(crate) fn enter(&self, dir: &Arc<Path>) {
        if let Ok(mut current) = self.current.try_lock() {
            *current = Some(Arc::clone(dir));
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
