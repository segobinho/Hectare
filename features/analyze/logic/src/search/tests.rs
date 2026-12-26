use super::{Found, largest, search};
use crate::{AgeFilter, Cancel, Filter};
use hectare_core::{ByteSize, EntryKind, FileKind, NodeId, Timestamp, Tree};
use hectare_testkit::nested::{self, dir, file};
use proptest::prelude::*;
use std::cmp::Reverse;

/// Todos os arquivos, por um caminho mais lento e mais simples.
fn slow_files(tree: &Tree) -> Vec<NodeId> {
    let (mut files, mut pending) = (Vec::new(), vec![tree.root().id()]);
    while let Some(folder) = pending.pop() {
        for entry in tree.children(folder) {
            match entry.kind() {
                EntryKind::Dir => pending.push(entry.id()),
                _ => files.push(entry.id()),
            }
        }
    }
    files.sort_by_key(|&id| (Reverse(tree.get(id).unwrap().disk()), id));
    files
}

fn ids(found: &Found) -> Vec<NodeId> {
    found.hits.iter().map(|hit| hit.id).collect()
}

proptest! {
    #[test]
    fn agrees_with_checking_each_file(
        items in nested::items(),
        size in any::<u32>(),
        days in 0..20_000_u32,
        limit in 0..40_usize,
    ) {
        let tree = nested::tree(&items).unwrap();
        let now = Timestamp::from_unix(i64::from(u32::MAX)).unwrap();
        let cancel = Cancel::default();
        let files = slow_files(&tree);
        let filter = Filter {
            kind: Some(FileKind::Video),
            larger_than: Some(ByteSize::new(size.into())),
            age: Some(AgeFilter::OlderThan(days)),
            ..Filter::default()
        };
        let expected: Vec<_> = files.iter().copied().filter(|&id| {
            let entry = tree.get(id).unwrap();
            entry.name().ends_with(b".mp4")
                && entry.disk().bytes() > size.into()
                && entry.modified().is_some_and(|modified| {
                    now.unix() - modified.unix() > i64::from(days) * 86_400
                })
        }).collect();
        prop_assert_eq!(ids(&search(&tree, &filter, now, &cancel).unwrap()), expected);

        let top = largest(&tree, limit, &cancel).unwrap();
        prop_assert_eq!(ids(&top), &files[..limit.min(files.len())]);
        let all = search(&tree, &Filter::default(), now, &cancel).unwrap();
        prop_assert_eq!(all.total, tree.root().disk());
        prop_assert_eq!(ids(&all), files);
    }
}

/// Passa de uma parte, para que várias threads trabalhem.
fn wide() -> Tree {
    let folder = |index: u64| {
        let files = (0..500).map(|n| file(&format!("{n}.jpg"), (index * 500 + n) % 7_919));
        dir(&index.to_string(), files.collect())
    };
    nested::tree(&(0..200).map(folder).collect::<Vec<_>>()).unwrap()
}

#[test]
fn many_threads_give_the_same_order_every_time() {
    let (tree, cancel) = (wide(), Cancel::default());
    let files = slow_files(&tree);
    for _ in 0..10 {
        let all = search(&tree, &Filter::default(), Timestamp::LAST, &cancel).unwrap();
        assert_eq!(ids(&all), files);
        assert_eq!(
            ids(&largest(&tree, 1_000, &cancel).unwrap()),
            files[..1_000]
        );
    }
}

#[test]
fn a_cancelled_search_gives_nothing() {
    let (tree, cancel) = (wide(), Cancel::default());
    cancel.clone().cancel();
    assert!(search(&tree, &Filter::default(), Timestamp::LAST, &cancel).is_none());
    assert!(largest(&tree, 10, &cancel).is_none());
}
