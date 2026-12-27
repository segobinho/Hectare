//! O que mudou entre duas leituras.

use hectare_core::{ByteSize, Entry, EntryKind, NodeId, Tree};
use std::{
    cmp::Reverse,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use walk::{Walk, match_items};

#[cfg(test)]
mod tests;
mod walk;

/// Se um nome que só trocou maiúsculas por minúsculas é outro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    /// É outro nome, como no Linux.
    Matters,
    /// É o mesmo nome, como no Windows.
    Ignored,
}

impl Case {
    /// A regra do sistema de onde a pasta `root` veio.
    #[must_use]
    pub fn of(root: &[u8]) -> Self {
        if crate::format::is_windows_path(root) {
            Self::Ignored
        } else {
            Self::Matters
        }
    }
}

/// O que houve com um item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Change {
    /// Não existia antes.
    New,
    /// Ocupa mais espaço.
    Grew,
    /// Ocupa menos espaço.
    Shrank,
    /// Não existe mais.
    Gone,
    /// Ocupa o mesmo espaço.
    Same,
    /// A pasta não foi lida por completo em uma das datas.
    Unknown,
}

/// O mesmo item nas duas leituras. Pelo menos um dos lados existe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    /// Posição na leitura antiga.
    pub before: Option<NodeId>,
    /// Posição na leitura nova.
    pub after: Option<NodeId>,
}

/// Um item comparado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    /// O item.
    pub item: Pair,
    /// O que houve.
    pub change: Change,
    /// Bytes a mais, ou a menos, no disco. Em [`Change::Unknown`] é zero.
    pub difference: i64,
}

/// Quantos arquivos tiveram a mesma mudança, e quanto ela somou.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    /// Arquivos.
    pub files: usize,
    /// Bytes a mais ou a menos.
    pub difference: i64,
}

/// Uma pasta que existe nas duas leituras.
#[derive(Clone, Copy, Debug)]
struct Folder {
    before: NodeId,
    after: NodeId,
    /// Diferença das pastas de dentro que não dá para comparar.
    skipped: i64,
    has_unknown: bool,
}

/// Duas leituras da mesma pasta, comparadas pelo nome dos itens.
///
/// A soma das diferenças dos arquivos é sempre a da pasta. O que não pôde ser
/// lido em uma das datas fica fora das duas contas.
#[derive(Clone, Debug)]
pub struct Comparison {
    before: Arc<Tree>,
    after: Arc<Tree>,
    case: Case,
    /// Pastas das duas leituras, em ordem de [`Folder::after`].
    folders: Vec<Folder>,
    /// Pastas que não dá para comparar, em ordem, na leitura nova e na antiga.
    unknown: Vec<NodeId>,
    unknown_before: Vec<NodeId>,
    files: Vec<Row>,
    /// Posição em `files` dos que ainda existem, em ordem.
    changed: Vec<(NodeId, u32)>,
    counts: [Count; 4],
}

impl Comparison {
    /// Compara duas leituras. Devolve `None` se `cancel` passar a valer.
    #[must_use]
    pub fn new(
        before: Arc<Tree>,
        after: Arc<Tree>,
        case: Case,
        cancel: &AtomicBool,
    ) -> Option<Self> {
        let mut walk = Walk {
            before: &before,
            after: &after,
            case,
            folders: Vec::new(),
            unknown: Vec::new(),
            unknown_before: Vec::new(),
            files: Vec::new(),
        };
        walk.run(cancel)?;
        let Walk {
            mut folders,
            mut unknown,
            mut unknown_before,
            mut files,
            ..
        } = walk;
        folders.sort_unstable_by_key(|folder| folder.after);
        unknown.sort_unstable();
        unknown_before.sort_unstable();
        files.sort_unstable_by_key(order);
        let mut changed: Vec<_> = (0..)
            .zip(&files)
            .filter_map(|(index, row)| Some((row.item.after?, index)))
            .collect();
        changed.sort_unstable();
        let mut counts = [Count::default(); 4];
        for row in &files {
            if let Some(count) = position(row.change).map(|at| &mut counts[at]) {
                count.files += 1;
                count.difference = count.difference.saturating_add(row.difference);
            }
        }
        (!cancel.load(Ordering::Relaxed)).then_some(Self {
            before,
            after,
            case,
            folders,
            unknown,
            unknown_before,
            files,
            changed,
            counts,
        })
    }

    /// A leitura antiga.
    #[must_use]
    pub const fn before(&self) -> &Arc<Tree> {
        &self.before
    }

    /// A leitura nova.
    #[must_use]
    pub const fn after(&self) -> &Arc<Tree> {
        &self.after
    }

    /// A pasta em que as duas leituras começaram.
    #[must_use]
    pub fn root(&self) -> Row {
        self.row(Pair {
            before: Some(self.before.root().id()),
            after: Some(self.after.root().id()),
        })
    }

    /// Arquivos novos, maiores, menores e que sumiram, da maior diferença para
    /// a menor. Uma pasta inteira que surgiu aparece como os arquivos dela.
    #[must_use]
    pub fn files(&self) -> &[Row] {
        &self.files
    }

    /// Quantos arquivos tiveram esta mudança. É zero nas que [`Self::files`]
    /// não mostra.
    #[must_use]
    pub fn count(&self, change: Change) -> Count {
        position(change).map_or_else(Count::default, |at| self.counts[at])
    }

    /// Conteúdo de uma pasta nas duas leituras, da maior diferença para a menor.
    #[must_use]
    pub fn children(&self, folder: Pair) -> Vec<Row> {
        let list = |tree: &Tree, id: Option<NodeId>| {
            id.map(|id| {
                tree.children(id)
                    .map(|entry| entry.id())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
        };
        let (before, after) = (
            list(&self.before, folder.before),
            list(&self.after, folder.after),
        );
        // Uma pasta que não foi lida em uma das datas não diz o que é novo.
        let is_unknown = self.is_in_unknown(folder);
        let mut rows = Vec::with_capacity(before.len().max(after.len()));
        match_items(
            &self.before,
            &self.after,
            before,
            after,
            self.case,
            |item| {
                rows.push(if is_unknown {
                    Row::unknown(item)
                } else {
                    self.known_row(item)
                });
            },
        );
        rows.sort_by_key(|row| {
            let size = self.size_after(row.item).max(self.size_before(row.item));
            (Reverse(row.difference.unsigned_abs()), Reverse(size))
        });
        rows
    }

    /// Compara um item que está em uma pasta comum às duas leituras.
    #[must_use]
    pub fn row(&self, item: Pair) -> Row {
        if self.is_in_unknown(item) {
            Row::unknown(item)
        } else {
            self.known_row(item)
        }
    }

    /// Como [`Self::row`], para um item de uma pasta que dá para comparar.
    fn known_row(&self, item: Pair) -> Row {
        let (before, after) = (item.before, item.after);
        let (Some(before), Some(after)) = (before, after) else {
            return one_sided(item, self.size_before(item), self.size_after(item));
        };
        let mut difference = signed(self.size_after(item), self.size_before(item));
        if self.unknown.binary_search(&after).is_ok() {
            return Row::unknown(item);
        }
        if let Some(folder) = self.folder(after)
            && folder.before == before
        {
            difference = difference.saturating_sub(folder.skipped);
        }
        Row {
            item,
            change: of_difference(difference),
            difference,
        }
    }

    /// O que houve com um item da leitura nova.
    #[must_use]
    pub fn of(&self, item: NodeId) -> Row {
        if let Ok(at) = self.changed.binary_search_by_key(&item, |&(id, _)| id) {
            return self.files[self.changed[at].1 as usize];
        }
        let new = Pair {
            before: None,
            after: Some(item),
        };
        let mut current = item;
        loop {
            if self.unknown.binary_search(&current).is_ok() {
                return Row::unknown(new);
            }
            if let Some(folder) = self.folder(current) {
                if current == item {
                    return self.row(Pair {
                        before: Some(folder.before),
                        after: Some(item),
                    });
                }
                break;
            }
            match self.after.get(current).and_then(|entry| entry.parent()) {
                Some(parent) => current = parent,
                None => break,
            }
        }
        let is_folder = self
            .after
            .get(item)
            .is_some_and(|entry| entry.kind() == EntryKind::Dir);
        if is_folder {
            // Nenhuma pasta com este nome existia antes.
            return self.row(new);
        }
        Row {
            item: new,
            change: Change::Same,
            difference: 0,
        }
    }

    /// Indica se alguma pasta dentro desta não pôde ser comparada.
    #[must_use]
    pub fn has_unknown(&self, folder: Pair) -> bool {
        folder
            .after
            .and_then(|after| self.folder(after))
            .is_some_and(|folder| folder.has_unknown)
    }

    /// Espaço na leitura antiga. É zero se o item não existia.
    #[must_use]
    pub fn size_before(&self, item: Pair) -> ByteSize {
        size(&self.before, item.before)
    }

    /// Espaço na leitura nova. É zero se o item não existe mais.
    #[must_use]
    pub fn size_after(&self, item: Pair) -> ByteSize {
        size(&self.after, item.after)
    }

    /// O item na leitura mais nova em que ele existe.
    #[must_use]
    pub fn entry(&self, item: Pair) -> Option<Entry<'_>> {
        let (tree, id) = self.place(item)?;
        tree.get(id)
    }

    /// O item na leitura mais nova em que ele existe, e a árvore dela.
    #[must_use]
    pub fn place(&self, item: Pair) -> Option<(&Tree, NodeId)> {
        let after = item.after.map(|id| (&*self.after, id));
        after.or_else(|| item.before.map(|id| (&*self.before, id)))
    }

    fn folder(&self, after: NodeId) -> Option<&Folder> {
        let at = self
            .folders
            .binary_search_by_key(&after, |folder| folder.after)
            .ok()?;
        Some(&self.folders[at])
    }

    fn is_in_unknown(&self, item: Pair) -> bool {
        let is_inside = |tree: &Tree, unknown: &[NodeId], mut current: Option<NodeId>| {
            while let Some(id) = current {
                if unknown.binary_search(&id).is_ok() {
                    return true;
                }
                current = tree.get(id).and_then(|entry| entry.parent());
            }
            false
        };
        is_inside(&self.after, &self.unknown, item.after)
            || is_inside(&self.before, &self.unknown_before, item.before)
    }
}

impl Row {
    const fn unknown(item: Pair) -> Self {
        Self {
            item,
            change: Change::Unknown,
            difference: 0,
        }
    }
}

const fn position(change: Change) -> Option<usize> {
    match change {
        Change::New => Some(0),
        Change::Grew => Some(1),
        Change::Shrank => Some(2),
        Change::Gone => Some(3),
        Change::Same | Change::Unknown => None,
    }
}

/// Da maior diferença para a menor. Os empates têm sempre a mesma ordem.
fn order(row: &Row) -> (Reverse<u64>, Option<NodeId>, Option<NodeId>) {
    let size = Reverse(row.difference.unsigned_abs());
    (size, row.item.after, row.item.before)
}

fn size(tree: &Tree, id: Option<NodeId>) -> ByteSize {
    id.and_then(|id| tree.get(id))
        .map_or(ByteSize::ZERO, |entry| entry.disk())
}

/// `after - before`. Só um disco com mais de 8 exabytes passaria do limite.
fn signed(after: ByteSize, before: ByteSize) -> i64 {
    let difference = i128::from(after.bytes()) - i128::from(before.bytes());
    i64::try_from(difference).unwrap_or(if difference < 0 { i64::MIN } else { i64::MAX })
}

const fn of_difference(difference: i64) -> Change {
    match difference {
        0 => Change::Same,
        1.. => Change::Grew,
        _ => Change::Shrank,
    }
}

fn one_sided(item: Pair, before: ByteSize, after: ByteSize) -> Row {
    Row {
        item,
        change: if item.after.is_some() {
            Change::New
        } else {
            Change::Gone
        },
        difference: signed(after, before),
    }
}
