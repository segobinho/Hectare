//! O caminho pelas duas árvores, que casa os itens pelo nome.

use super::{Case, Folder, Pair, Row, of_difference, one_sided, signed, size};
use crate::format::lower;
use hectare_core::{ByteSize, Completeness, Entry, EntryKind, NodeId, Tree};
use std::sync::atomic::{AtomicBool, Ordering};

/// Uma passada pelas duas árvores ao mesmo tempo, sem recursão.
pub(super) struct Walk<'a> {
    pub(super) before: &'a Tree,
    pub(super) after: &'a Tree,
    pub(super) case: Case,
    pub(super) folders: Vec<Folder>,
    pub(super) unknown: Vec<NodeId>,
    pub(super) unknown_before: Vec<NodeId>,
    pub(super) files: Vec<Row>,
}

impl Walk<'_> {
    pub(super) fn run(&mut self, cancel: &AtomicBool) -> Option<()> {
        // Pasta em comum e a posição, em `folders`, da que a contém.
        let mut pending = vec![(self.before.root().id(), self.after.root().id(), 0)];
        let mut parents = Vec::new();
        while let Some((before, after, parent)) = pending.pop() {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let (old, new) = (self.before.get(before)?, self.after.get(after)?);
            if is_unread(&old) || is_unread(&new) {
                self.unknown.push(after);
                self.unknown_before.push(before);
                // A raiz não tem pasta acima.
                if let Some(folder) = self.folders.get_mut(parent) {
                    folder.has_unknown = true;
                    let skipped = signed(new.disk(), old.disk());
                    folder.skipped = folder.skipped.saturating_add(skipped);
                }
                continue;
            }
            let position = self.folders.len();
            self.folders.push(Folder {
                before,
                after,
                skipped: 0,
                has_unknown: false,
            });
            parents.push(parent);
            self.compare(before, after, |before, after| {
                pending.push((before, after, position));
            });
        }
        // A pasta de cima sempre entrou antes. Do fim para o começo, cada uma
        // já está completa quando é somada à de cima.
        for position in (1..self.folders.len()).rev() {
            let Folder {
                skipped,
                has_unknown,
                ..
            } = self.folders[position];
            let parent = &mut self.folders[parents[position]];
            parent.skipped = parent.skipped.saturating_add(skipped);
            parent.has_unknown |= has_unknown;
        }
        Some(())
    }

    /// Compara o conteúdo de duas pastas. As pastas em comum vão para `enter`.
    fn compare(&mut self, before: NodeId, after: NodeId, mut enter: impl FnMut(NodeId, NodeId)) {
        let ids = |tree: &Tree, id| tree.children(id).map(|entry| entry.id()).collect();
        let (old, new) = (ids(self.before, before), ids(self.after, after));
        let (before, after) = (self.before, self.after);
        match_items(before, after, old, new, self.case, |item| match item {
            Pair {
                before: Some(old),
                after: Some(new),
            } => {
                let is_folder = after
                    .get(new)
                    .is_some_and(|new| new.kind() == EntryKind::Dir);
                if is_folder {
                    enter(old, new);
                    return;
                }
                let difference = signed(size(after, Some(new)), size(before, Some(old)));
                if difference != 0 {
                    self.files.push(Row {
                        item,
                        change: of_difference(difference),
                        difference,
                    });
                }
            }
            _ => self.add_all(item),
        });
    }

    /// Acrescenta um item que só existe de um lado, com tudo que há dentro.
    fn add_all(&mut self, item: Pair) {
        let is_new = item.after.is_some();
        let tree = if is_new { self.after } else { self.before };
        let mut pending: Vec<_> = item.after.or(item.before).into_iter().collect();
        while let Some(id) = pending.pop() {
            let Some(entry) = tree.get(id) else { continue };
            if entry.kind() == EntryKind::Dir {
                pending.extend(tree.children(id).map(|child| child.id()));
                continue;
            }
            let item = Pair {
                before: (!is_new).then_some(id),
                after: is_new.then_some(id),
            };
            let none = ByteSize::ZERO;
            let (before, after) = if is_new {
                (none, entry.disk())
            } else {
                (entry.disk(), none)
            };
            self.files.push(one_sided(item, before, after));
        }
    }
}

/// Indica se o conteúdo da pasta não é conhecido por inteiro.
fn is_unread(folder: &Entry<'_>) -> bool {
    folder.is_ignored() || folder.completeness() == Completeness::Partial
}

/// Junta os itens de duas pastas pelo nome. Uma pasta e um arquivo com o mesmo
/// nome são itens diferentes.
pub(super) fn match_items(
    before: &Tree,
    after: &Tree,
    mut old: Vec<NodeId>,
    mut new: Vec<NodeId>,
    case: Case,
    mut found: impl FnMut(Pair),
) {
    let name = |tree: &Tree, id| tree.get(id).map_or(&[][..], |entry| entry.name()).to_vec();
    let mut pair = |old: NodeId, new: NodeId| {
        let is_folder = |tree: &Tree, id| {
            let entry = tree.get(id);
            entry.is_some_and(|entry| entry.kind() == EntryKind::Dir)
        };
        let (before, after) = if is_folder(before, old) == is_folder(after, new) {
            (Some(old), Some(new))
        } else {
            found(Pair {
                before: Some(old),
                after: None,
            });
            (None, Some(new))
        };
        found(Pair { before, after });
    };
    // Quase toda pasta tem os mesmos nomes na mesma ordem nas duas leituras.
    let same_name = |old: NodeId, new: NodeId| {
        let (old, new) = (before.get(old), after.get(new));
        old.zip(new)
            .is_some_and(|(old, new)| old.name() == new.name())
    };
    let equal = old
        .iter()
        .zip(&new)
        .take_while(|&(&old, &new)| same_name(old, new))
        .count();
    for (old, new) in old.drain(..equal).zip(new.drain(..equal)) {
        pair(old, new);
    }
    merge(
        &mut old,
        &mut new,
        |tree, id| name(tree, id),
        (before, after),
        &mut pair,
    );
    if case == Case::Ignored {
        // Só depois de juntar os nomes iguais: uma pasta do Windows pode ter,
        // em casos raros, dois nomes que só diferem nas maiúsculas.
        merge(
            &mut old,
            &mut new,
            |tree, id| lower(&name(tree, id)),
            (before, after),
            &mut pair,
        );
    }
    for before in old {
        found(Pair {
            before: Some(before),
            after: None,
        });
    }
    for after in new {
        found(Pair {
            before: None,
            after: Some(after),
        });
    }
}

/// Tira das duas listas os itens com a mesma `key` e os entrega a `pair`.
fn merge(
    old: &mut Vec<NodeId>,
    new: &mut Vec<NodeId>,
    key: impl Fn(&Tree, NodeId) -> Vec<u8>,
    (before, after): (&Tree, &Tree),
    pair: &mut impl FnMut(NodeId, NodeId),
) {
    if old.is_empty() || new.is_empty() {
        return;
    }
    let sorted = |tree: &Tree, ids: &mut Vec<NodeId>| {
        let mut keyed: Vec<_> = ids.drain(..).map(|id| (key(tree, id), id)).collect();
        keyed.sort_unstable();
        keyed
    };
    let mut left = sorted(before, old).into_iter().peekable();
    let mut right = sorted(after, new).into_iter().peekable();
    while let (Some((a, _)), Some((b, _))) = (left.peek(), right.peek()) {
        match a.cmp(b) {
            std::cmp::Ordering::Less => old.extend(left.next().map(|(_, id)| id)),
            std::cmp::Ordering::Greater => new.extend(right.next().map(|(_, id)| id)),
            std::cmp::Ordering::Equal => {
                if let Some(((_, old), (_, new))) = left.next().zip(right.next()) {
                    pair(old, new);
                }
            }
        }
    }
    old.extend(left.map(|(_, id)| id));
    new.extend(right.map(|(_, id)| id));
}
