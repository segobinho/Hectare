//! Passa um gráfico para uma árvore atualizada sem mover nada.
//!
//! Enquanto o disco é acompanhado, a maioria das mudanças é pequena demais para
//! ser vista. Refazer o desenho a cada uma trocaria de lugar itens quase do
//! mesmo tamanho, e a tela não pararia quieta.

use crate::{
    Chart, Key,
    chart::{Cell, part},
};
use hectare_core::{ByteSize, Entry, NodeId, Tree};
use std::collections::HashMap;

#[cfg(test)]
mod tests;

/// Quanto o lado de uma forma pode estar errado, em pixels, antes de o desenho
/// ser refeito.
const TOLERANCE: f64 = 2.;

impl<S: Clone> Chart<S> {
    /// O mesmo desenho, com os números e os itens de `new`.
    ///
    /// `old` é a árvore deste gráfico, `folder` é a pasta dele em `new` e `area`
    /// é quanto ele ocupa, em pixels quadrados. Devolve `None` se a diferença
    /// fosse visível, e então o gráfico precisa ser calculado de novo. A
    /// diferença é medida desde esse cálculo, e não se acumula.
    #[must_use]
    pub fn updated(&self, old: &Tree, new: &Tree, folder: NodeId, area: f32) -> Option<Self> {
        let whole = self.measure.of(&new.get(folder)?);
        let is_close = |share: f64, size: u64| {
            let side = |share: f64| (share * f64::from(area)).sqrt();
            (side(share) - side(part(size, whole))).abs() <= TOLERANCE
        };
        let mut cells = self.cells.clone();
        let first = cells.first_mut()?;
        first.key = Key::Item(folder);
        first.size = ByteSize::new(whole);
        for index in 0..cells.len() {
            // A pasta vem antes do conteúdo, e por isso já está atualizada.
            let (Key::Item(parent), range) = (cells[index].key, cells[index].child_range()) else {
                continue;
            };
            if range.is_empty() {
                continue;
            }
            let mut left_out = self.pass_children(&mut cells[range], old, new, parent)?;
            let range = cells[index].child_range();
            for cell in &mut cells[range] {
                if matches!(cell.key, Key::Smaller(_)) {
                    cell.key = Key::Smaller(parent);
                    (cell.size, cell.count) = (ByteSize::new(left_out.0), left_out.1);
                    left_out = (0, 0);
                }
                if cell.count == 0 || !is_close(cell.share, cell.size.bytes()) {
                    return None;
                }
            }
            // Sem lugar para os menores, só o que não daria para ver.
            if !is_close(0., left_out.0) {
                return None;
            }
        }
        Some(Self {
            cells,
            measure: self.measure,
        })
    }

    /// Atualiza os itens de uma pasta e devolve o tamanho e a quantidade dos que
    /// não têm forma própria.
    fn pass_children(
        &self,
        cells: &mut [Cell<S>],
        old: &Tree,
        new: &Tree,
        parent: NodeId,
    ) -> Option<(u64, u32)> {
        let mut shown = HashMap::new();
        for (index, cell) in cells.iter().enumerate() {
            if let Key::Item(id) = cell.key {
                shown.insert(old.get(id)?.name(), (index, old.get(id)?));
            }
        }
        let mut left_out = (0, 0);
        for entry in new.children(parent) {
            let size = self.measure.of(&entry);
            if let Some((index, before)) = shown.remove(entry.name()) {
                if !is_same_kind(&before, &entry) || size == 0 {
                    return None;
                }
                let cell = &mut cells[index];
                cell.key = Key::Item(entry.id());
                cell.size = ByteSize::new(size);
            } else if size > 0 {
                left_out.0 += size;
                left_out.1 += 1;
            }
        }
        // Quem tinha forma e não existe mais deixaria um buraco.
        shown.is_empty().then_some(left_out)
    }
}

fn is_same_kind(a: &Entry<'_>, b: &Entry<'_>) -> bool {
    a.kind() == b.kind() && a.is_ignored() == b.is_ignored()
}
