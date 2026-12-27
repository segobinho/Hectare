//! Escolhas de quem varre.

use crate::Engine;
use std::{num::NonZeroUsize, path::PathBuf, thread};

/// Máximo de threads. Acima disso, o disco já é o limite.
pub(crate) const MAX_THREADS: usize = 32;

/// Cada thread passa parte do tempo esperando o disco, então duas por núcleo
/// o aproveitam melhor. Vale também para HD. As medições estão em
/// `features/scan/README.md`.
const THREADS_PER_CORE: usize = 2;

/// Como a varredura deve ser feita.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Quantas threads leem pastas, até 32. Sem valor, duas por núcleo.
    pub threads: Option<NonZeroUsize>,
    /// Como varrer.
    pub engine: Engine,
    /// Pedir permissão ao Windows quando a MFT exigir administrador.
    ///
    /// Só um processo auxiliar a recebe. Ele é este mesmo programa, que
    /// precisa chamar [`run_helper`](crate::run_helper) ao começar.
    pub elevate: bool,
    /// Pastas que aparecem na árvore marcadas como ignoradas, sem conteúdo nem
    /// tamanho. Precisam estar escritas como a raiz escolhida: um atalho para
    /// a mesma pasta não conta. As que estão fora da raiz não fazem diferença.
    pub ignored: Vec<PathBuf>,
    /// A árvore vai ser atualizada por [`rescan`](crate::rescan). Isso guarda
    /// mais 4 bytes por item no NTFS, e até 8 no Linux.
    pub updatable: bool,
}

impl Options {
    pub(crate) fn thread_count(&self) -> usize {
        let threads = self.threads.map_or_else(
            || thread::available_parallelism().map_or(1, NonZeroUsize::get) * THREADS_PER_CORE,
            NonZeroUsize::get,
        );
        threads.min(MAX_THREADS)
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_THREADS, Options, THREADS_PER_CORE};
    use std::num::NonZeroUsize;

    #[test]
    fn the_number_asked_wins_up_to_the_maximum() {
        let ask = |threads| {
            let threads = NonZeroUsize::new(threads);
            let options = Options {
                threads,
                ..Options::default()
            };
            options.thread_count()
        };
        assert_eq!((ask(1), ask(7), ask(1000)), (1, 7, MAX_THREADS));
        let cores = std::thread::available_parallelism().unwrap().get();
        assert_eq!(ask(0), (cores * THREADS_PER_CORE).min(MAX_THREADS));
    }
}
