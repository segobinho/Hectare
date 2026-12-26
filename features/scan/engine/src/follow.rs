//! Entrega retratos da árvore a quem mostra a varredura.

use crate::{Control, ignored::Ignored};
use hectare_core::TreeBuilder;
use std::{
    path::Path,
    time::{Duration, Instant},
};

#[cfg(test)]
mod tests;

/// Menor intervalo entre dois retratos. Mais do que isso ninguém acompanha.
pub(crate) const INTERVAL: Duration = Duration::from_millis(100);

/// O tempo entre dois retratos é no mínimo este tanto do custo de um, para que
/// a varredura não atrase mais do que 5%.
const REST: u32 = 20;

/// Itens mostrados de cada pasta. Os outros viram uma contagem.
const ITEMS: usize = 200;

/// O que toda varredura precisa saber, qualquer que seja o motor.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Target<'a> {
    /// Caminho que aparece como raiz.
    pub(crate) shown: &'a Path,
    pub(crate) ignored: &'a Ignored,
    pub(crate) control: &'a Control,
}

#[cfg(test)]
impl<'a> Target<'a> {
    /// Sem nenhuma pasta ignorada.
    pub(crate) fn plain(shown: &'a Path, control: &'a Control) -> Self {
        static NOTHING: Ignored = Ignored::none();
        Self {
            shown,
            ignored: &NOTHING,
            control,
        }
    }
}

/// Tira retratos na hora certa. Sem ninguém interessado, não faz nada.
#[derive(Debug)]
pub(crate) struct Publisher<'a> {
    control: &'a Control,
    next: Instant,
}

impl<'a> Publisher<'a> {
    pub(crate) fn new(control: &'a Control) -> Self {
        Self {
            control,
            next: Instant::now(),
        }
    }

    /// Tira um retrato, se já for hora.
    pub(crate) fn offer(&mut self, tree: &mut TreeBuilder) {
        let start = Instant::now();
        if start < self.next {
            return;
        }
        if let Some(folders) = self.control.followed() {
            self.control.publish(tree.preview(&folders, ITEMS));
        }
        self.next = start + rest_after(start.elapsed());
    }
}

fn rest_after(cost: Duration) -> Duration {
    INTERVAL.max(cost.saturating_mul(REST))
}
