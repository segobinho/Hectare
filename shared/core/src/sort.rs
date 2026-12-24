//! Ordem do conteúdo de uma pasta.

use crate::{Entry, NodeId, Tree};
use std::cmp::Ordering;

#[cfg(test)]
mod tests;

/// O que decide a ordem.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SortKey {
    /// Espaço ocupado no disco.
    Disk,
    /// Tamanho do conteúdo.
    Logical,
    /// Nome, byte a byte.
    Name,
    /// Data. Itens sem data contam como os mais antigos.
    Modified,
    /// Total de arquivos e pastas dentro do item.
    Items,
}

/// Sentido da ordem.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Do menor para o maior.
    Ascending,
    /// Do maior para o menor.
    Descending,
}

impl Tree {
    /// Conteúdo de uma pasta em ordem.
    ///
    /// Empates seguem o nome, sempre do menor para o maior, para que a lista
    /// não mude de uma varredura para outra.
    #[must_use]
    pub fn sorted_children(
        &self,
        id: NodeId,
        key: SortKey,
        direction: Direction,
    ) -> Vec<Entry<'_>> {
        let mut entries: Vec<_> = self.children(id).collect();
        entries.sort_unstable_by(|a, b| {
            let order = compare(a, b, key);
            let order = match direction {
                Direction::Ascending => order,
                Direction::Descending => order.reverse(),
            };
            order
                .then_with(|| a.name().cmp(b.name()))
                .then_with(|| a.id().cmp(&b.id()))
        });
        entries
    }
}

fn compare(a: &Entry<'_>, b: &Entry<'_>, key: SortKey) -> Ordering {
    // Cabe em 64 bits: cada parcela tem 32.
    let items = |entry: &Entry<'_>| u64::from(entry.file_count()) + u64::from(entry.dir_count());
    match key {
        SortKey::Disk => a.disk().cmp(&b.disk()),
        SortKey::Logical => a.logical().cmp(&b.logical()),
        SortKey::Name => a.name().cmp(b.name()),
        SortKey::Modified => a.modified().cmp(&b.modified()),
        SortKey::Items => items(a).cmp(&items(b)),
    }
}
