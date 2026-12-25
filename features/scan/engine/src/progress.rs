//! Progresso e cancelamento, compartilhados com quem mostra a varredura.

use crate::sys;
use hectare_core::ByteSize;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, PoisonError,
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
        let current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        let current = current.clone();
        Progress {
            items: self.items.load(Relaxed),
            disk: ByteSize::new(self.disk.load(Relaxed)),
            issues: self.issues.load(Relaxed),
            current: current.map(|path| sys::path::for_people(&path)),
        }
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
