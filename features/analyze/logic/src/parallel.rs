//! Percorre a árvore com todos os núcleos.

use hectare_core::{Entry, Tree};
use std::{
    num::NonZeroUsize,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
};

/// Itens por parte. Pequena o bastante para que ninguém fique esperando o
/// último, e para que um cancelamento seja notado logo.
const PART: NonZeroUsize = NonZeroUsize::new(16_384).unwrap();

/// Pedido para desistir de um cálculo. As cópias valem pelo mesmo pedido.
#[derive(Clone, Debug, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    /// Pede para parar.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Indica se alguém pediu para parar.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Chama `work` para cada parte da árvore. Cada thread tem o próprio `State`,
/// e todos são devolvidos no fim. Devolve `None` se alguém cancelar.
pub(crate) fn walk<'tree, State: Default + Send>(
    tree: &'tree Tree,
    cancel: &Cancel,
    work: impl Fn(&mut State, &mut dyn Iterator<Item = Entry<'tree>>) + Sync,
) -> Option<Vec<State>> {
    let parts = tree.parts(PART).len();
    let next = AtomicUsize::new(0);
    let run = || {
        let mut state = State::default();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            if cancel.is_cancelled() {
                return state;
            }
            let Some(mut part) = tree.parts(PART).nth(index) else {
                return state;
            };
            work(&mut state, &mut part);
        }
    };
    let threads = thread::available_parallelism().map_or(1, NonZeroUsize::get);
    let states = thread::scope(|scope| {
        // A thread atual também trabalha. Uma árvore pequena não abre outras.
        let others: Vec<_> = (1..threads.min(parts)).map(|_| scope.spawn(run)).collect();
        let mut states = vec![run()];
        for other in others {
            match other.join() {
                Ok(state) => states.push(state),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        states
    });
    (!cancel.is_cancelled()).then_some(states)
}
