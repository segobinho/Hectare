//! Escolhas de quem varre.

use std::{num::NonZeroUsize, thread};

/// Máximo de threads. Acima disso, o disco já é o limite.
pub(crate) const MAX_THREADS: usize = 32;

/// Como a varredura deve ser feita.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// Quantas threads leem pastas, até 32. Sem valor, uma por núcleo.
    pub threads: Option<NonZeroUsize>,
}

impl Options {
    pub(crate) fn thread_count(&self) -> usize {
        self.threads
            .or_else(|| thread::available_parallelism().ok())
            .map_or(1, NonZeroUsize::get)
            .min(MAX_THREADS)
    }
}
