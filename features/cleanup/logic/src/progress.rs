use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

/// Andamento de uma conferência ou de uma limpeza. A janela lê, e quem
/// trabalha escreve.
#[derive(Debug, Default)]
pub struct Progress {
    files: AtomicU64,
    bytes: AtomicU64,
    current: AtomicUsize,
    stopped: AtomicBool,
}

impl Progress {
    /// Pede para parar. O que já saiu não volta.
    pub fn stop(&self) {
        self.stopped.store(true, Relaxed);
    }

    /// Indica se alguém pediu para parar.
    #[must_use]
    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Relaxed)
    }

    /// Arquivos vistos ou apagados até agora.
    #[must_use]
    pub fn files(&self) -> u64 {
        self.files.load(Relaxed)
    }

    /// Tamanho do conteúdo desses arquivos, em bytes.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        self.bytes.load(Relaxed)
    }

    /// Posição, no plano, do item que está sendo apagado.
    #[must_use]
    pub fn current(&self) -> usize {
        self.current.load(Relaxed)
    }

    pub(crate) fn begin(&self, item: usize) {
        self.current.store(item, Relaxed);
    }

    pub(crate) fn add(&self, files: u64, bytes: u64) {
        self.files.fetch_add(files, Relaxed);
        self.bytes.fetch_add(bytes, Relaxed);
    }
}
