//! O que cada linha da tela mostra.

use hectare_core::{ByteSize, EntryKind, FileKind, ItemPath, Timestamp, Tree};
use hectare_ops::Reason;
use hectare_session::CleanupList;

/// Uma linha da lista de limpeza ou do que ficou.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub item: ItemPath,
    /// `None` em pastas, que não têm a cor de um tipo.
    pub kind: Option<FileKind>,
    pub size: ByteSize,
    pub modified: Option<Timestamp>,
    pub is_checked: bool,
    /// Por que ficou, no resultado.
    pub reason: Option<Reason>,
}

/// As linhas da lista, da maior para a menor.
pub(crate) fn list_rows(tree: &Tree, list: &CleanupList) -> Vec<Row> {
    let items: Vec<_> = list.iter().map(|(item, _)| item.clone()).collect();
    let mut rows = rows(tree, &items);
    for row in &mut rows {
        row.is_checked = list.is_checked(&row.item);
    }
    rows
}

/// Descreve itens, do maior para o menor.
pub(crate) fn rows(tree: &Tree, items: &[ItemPath]) -> Vec<Row> {
    let mut rows: Vec<_> = tree
        .find_all(items)
        .into_iter()
        .filter_map(|id| {
            let entry = tree.get(id)?;
            Some(Row {
                item: tree.item_path(id)?,
                kind: (entry.kind() != EntryKind::Dir).then(|| FileKind::of(&entry)),
                size: entry.disk(),
                modified: entry.modified(),
                is_checked: false,
                reason: None,
            })
        })
        .collect();
    rows.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.item.cmp(&b.item)));
    rows
}
