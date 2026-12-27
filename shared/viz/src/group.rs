//! Escolha do que aparece em uma pasta. O resto é somado.

use crate::Measure;
use hectare_core::{Entry, NodeId, Tree};
use std::cmp::Ordering;

#[cfg(test)]
mod tests;

/// O que mostrar de uma pasta.
#[derive(Debug, Default)]
pub(crate) struct Group<'a> {
    /// Itens que aparecem, do maior para o menor.
    pub(crate) visible: Vec<Entry<'a>>,
    /// Soma dos que não aparecem.
    pub(crate) smaller: u64,
    /// Quantos não aparecem. Itens de tamanho zero não contam.
    pub(crate) hidden: u32,
}

impl Group<'_> {
    fn hide(&mut self, size: u64, count: u32) {
        self.smaller += size;
        self.hidden += count;
    }
}

/// Separa os itens de `folder` com pelo menos `min` bytes, até `room` lugares.
///
/// A soma dos menores também ocupa um lugar. Os itens pequenos saem antes da
/// ordenação, porque uma pasta pode ter um milhão deles.
pub(crate) fn group(
    tree: &Tree,
    folder: NodeId,
    measure: Measure,
    min: f64,
    room: usize,
) -> Group<'_> {
    let mut group = Group::default();
    for entry in tree.children(folder) {
        let size = measure.of(&entry);
        if size == 0 {
            continue;
        }
        // Em um resumo, o que ficou de fora já vem somado.
        if let Some(count) = entry.left_out() {
            group.hide(size, count);
        } else if size as f64 >= min {
            group.visible.push(entry);
        } else {
            group.hide(size, 1);
        }
    }
    let order = |a: &Entry<'_>, b: &Entry<'_>| largest_first(measure, a, b);
    if group.visible.len() + usize::from(group.hidden > 0) > room {
        let keep = room.saturating_sub(1);
        group.visible.select_nth_unstable_by(keep, order);
        for entry in group.visible.split_off(keep) {
            group.hide(measure.of(&entry), 1);
        }
    }
    group.visible.sort_unstable_by(order);
    group
}

/// Empates seguem o nome, para que o desenho não mude de uma varredura para
/// outra.
fn largest_first(measure: Measure, a: &Entry<'_>, b: &Entry<'_>) -> Ordering {
    measure
        .of(b)
        .cmp(&measure.of(a))
        .then_with(|| a.name().cmp(b.name()))
        .then_with(|| a.id().cmp(&b.id()))
}
