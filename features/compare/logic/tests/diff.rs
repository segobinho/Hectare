//! A comparação dá o mesmo resultado que uma versão simples e lenta.

#![allow(
    clippy::unwrap_used,
    reason = "o Clippy só reconhece como teste as funções com `#[test]`"
)]

mod common;

use common::build;
use hectare_core::{Completeness, Entry, EntryKind, NodeId, Tree};
use hectare_snapshot::{Case, Change, Comparison, Pair};
use hectare_testkit::{
    generator::{Change as Edit, changes, model},
    reference::{Content, Model, Path, Reading},
};
use proptest::prelude::*;
use std::{
    collections::BTreeMap,
    sync::{Arc, atomic::AtomicBool},
};

/// Tamanho de cada arquivo, pelo caminho e pelo fato de ser ou não pasta.
fn files(tree: &Tree) -> BTreeMap<Path, u64> {
    let mut found = BTreeMap::new();
    let mut pending = vec![(tree.root(), Path::new())];
    while let Some((folder, path)) = pending.pop() {
        for child in tree.children(folder.id()) {
            let mut path = path.clone();
            path.push(child.name().to_vec());
            if child.kind() == EntryKind::Dir {
                pending.push((child, path));
            } else {
                found.insert(path, child.disk().bytes());
            }
        }
    }
    found
}

fn is_unread(folder: &Entry<'_>) -> bool {
    folder.is_ignored() || folder.completeness() == Completeness::Partial
}

fn find<'a>(tree: &'a Tree, path: &[Vec<u8>]) -> Option<Entry<'a>> {
    path.iter().try_fold(tree.root(), |folder, name| {
        tree.children(folder.id())
            .find(|child| child.name() == name)
    })
}

/// Indica se uma pasta acima do item existe nas duas árvores e não foi lida por
/// inteiro em uma delas.
fn is_unknown(before: &Tree, after: &Tree, path: &Path) -> bool {
    (0..path.len()).any(|end| {
        let folders = (find(before, &path[..end]), find(after, &path[..end]));
        let (Some(old), Some(new)) = folders else {
            return false;
        };
        let are_folders = old.kind() == EntryKind::Dir && new.kind() == EntryKind::Dir;
        are_folders && (is_unread(&old) || is_unread(&new))
    })
}

fn expected(before: &Tree, after: &Tree) -> Vec<(Path, Change, i64)> {
    let (old, new) = (files(before), files(after));
    let paths: std::collections::BTreeSet<_> = old.keys().chain(new.keys()).collect();
    paths
        .into_iter()
        .filter(|path| !is_unknown(before, after, path))
        .filter_map(|path| {
            let (change, difference) = match (old.get(path), new.get(path)) {
                (None, Some(&new)) => (Change::New, new as i64),
                (Some(&old), None) => (Change::Gone, -(old as i64)),
                (Some(&old), Some(&new)) if new > old => (Change::Grew, (new - old) as i64),
                (Some(&old), Some(&new)) if new < old => (Change::Shrank, -((old - new) as i64)),
                _ => return None,
            };
            Some((path.clone(), change, difference))
        })
        .collect()
}

fn path(tree: &Tree, mut id: NodeId) -> Path {
    let mut path = Path::new();
    while let Some(entry) = tree.get(id)
        && let Some(parent) = entry.parent()
    {
        path.insert(0, entry.name().to_vec());
        id = parent;
    }
    path
}

fn apply(model: &mut Model, edits: &[Edit]) {
    for edit in edits {
        match edit {
            Edit::Remove(at) => {
                let items: Vec<_> = model.live().skip(1).collect();
                if !items.is_empty() {
                    model.remove(*at.get(&items));
                }
            }
            Edit::Replace(at, new) => {
                let is_dir = |&index: &usize| {
                    let node = model.get(index).unwrap();
                    matches!(node.content, Content::Dir(_))
                };
                let dirs: Vec<_> = model.live().filter(is_dir).collect();
                let target = *at.get(&dirs);
                if !matches!(new.get(0).unwrap().content, Content::Dir(Reading::Never)) {
                    model.replace(target, new);
                }
            }
        }
    }
}

/// Em cada pasta, a diferença mostrada é a soma das linhas dela.
fn check_sums(comparison: &Comparison) {
    let mut pending = vec![comparison.root().item];
    while let Some(folder) = pending.pop() {
        let row = comparison.row(folder);
        let rows = comparison.children(folder);
        if row.change != Change::Unknown {
            let sum: i64 = rows.iter().map(|row| row.difference).sum();
            assert_eq!(sum, row.difference);
            let is_there =
                |id: &Option<_>, tree: &Tree| id.is_some_and(|id| tree.children(id).count() > 0);
            assert_eq!(
                !rows.is_empty(),
                is_there(&folder.before, comparison.before())
                    || is_there(&folder.after, comparison.after())
            );
        } else {
            assert!(rows.iter().all(|row| row.change == Change::Unknown));
        }
        for row in rows {
            if let Some(after) = row.item.after {
                let found = comparison.of(after);
                assert_eq!(
                    (found.change, found.difference),
                    (row.change, row.difference)
                );
            }
            if comparison.entry(row.item).unwrap().kind() == EntryKind::Dir {
                pending.push(row.item);
            }
        }
    }
}

proptest! {
    #[test]
    fn agrees_with_the_simple_version(old in model(40), edits in changes(4, 15)) {
        let mut new = old.clone();
        apply(&mut new, &edits);
        let (before, after) = (build(b"/", &old), build(b"/", &new));
        let expected = expected(&before, &after);
        let (before, after) = (Arc::new(before), Arc::new(after));
        let cancel = AtomicBool::new(false);
        let comparison = Comparison::new(before, after, Case::Matters, &cancel).unwrap();
        let mut found: Vec<_> = comparison
            .files()
            .iter()
            .map(|row| {
                let path = match row.item {
                    Pair { after: Some(id), .. } => path(comparison.after(), id),
                    Pair { before: Some(id), .. } => path(comparison.before(), id),
                    _ => unreachable!(),
                };
                (path, row.change, row.difference)
            })
            .collect();
        let sizes = comparison.files().iter().map(|row| row.difference.unsigned_abs());
        prop_assert!(sizes.is_sorted_by(|a, b| a >= b));
        let sum: i64 = found.iter().map(|(_, _, difference)| difference).sum();
        if comparison.root().change != Change::Unknown {
            prop_assert_eq!(comparison.root().difference, sum);
        }
        found.sort();
        prop_assert_eq!(found, expected);
        check_sums(&comparison);
    }

    #[test]
    fn a_reading_is_equal_to_itself(model in model(40)) {
        let tree = Arc::new(build(b"C:\\", &model));
        let cancel = AtomicBool::new(false);
        let same = Comparison::new(Arc::clone(&tree), tree, Case::Ignored, &cancel).unwrap();
        prop_assert_eq!(same.files(), []);
        prop_assert_eq!(same.root().difference, 0);
    }
}

#[test]
fn finds_an_item_in_the_newest_reading_that_has_it() {
    use hectare_testkit::nested::{file, tree};
    let before = Arc::new(tree(&[file("sumiu", 1), file("ficou", 2)]).unwrap());
    let after = Arc::new(tree(&[file("ficou", 9)]).unwrap());
    let cancel = AtomicBool::new(false);
    let comparison =
        Comparison::new(before.clone(), after.clone(), Case::Matters, &cancel).unwrap();
    let root = comparison.root().item;
    for row in comparison.children(root) {
        let (tree, id) = comparison.place(row.item).unwrap();
        let (expected, name) = match row.change {
            Change::Gone => (&*before, &b"sumiu"[..]),
            _ => (&*after, &b"ficou"[..]),
        };
        assert!(std::ptr::eq(tree, expected));
        assert_eq!(tree.get(id).unwrap().name(), name);
    }
    let nowhere = Pair {
        before: None,
        after: None,
    };
    assert!(comparison.place(nowhere).is_none());
}
