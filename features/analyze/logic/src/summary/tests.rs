use super::{Share, summarize};
use crate::Cancel;
use hectare_core::{Age, ByteSize, EntryKind, FileKind, Timestamp, Tree};
use hectare_testkit::nested;
use proptest::prelude::*;

const NOW: i64 = 1_700_000_000;

/// Soma dos arquivos de `folder` que `accepts` aceita.
fn slow(tree: &Tree, accepts: &dyn Fn(&hectare_core::Entry<'_>) -> bool) -> Share {
    let (mut share, mut pending) = (Share::default(), vec![tree.root().id()]);
    while let Some(folder) = pending.pop() {
        for entry in tree.children(folder) {
            if entry.kind() == EntryKind::Dir {
                pending.push(entry.id());
            } else if accepts(&entry) {
                share.files += 1;
                share.disk = ByteSize::new(share.disk.bytes() + entry.disk().bytes());
            }
        }
    }
    share
}

proptest! {
    #[test]
    fn agrees_with_summing_each_group_again(items in nested::items()) {
        let tree = nested::tree(&items).unwrap();
        let now = Timestamp::from_unix(NOW).unwrap();
        let summary = summarize(&tree, now, &Cancel::default()).unwrap();
        for kind in FileKind::ALL {
            prop_assert_eq!(summary.kind(kind), slow(&tree, &|entry| FileKind::of(entry) == kind));
        }
        for age in Age::ALL {
            let is_in = |entry: &hectare_core::Entry<'_>| {
                entry.modified().is_some_and(|modified| Age::at(now, modified) == age)
            };
            prop_assert_eq!(summary.age(age), slow(&tree, &is_in));
        }
        prop_assert_eq!(summary.undated, slow(&tree, &|entry| entry.modified().is_none()));
        prop_assert_eq!(summary.total(), slow(&tree, &|_| true));
        prop_assert_eq!(summary.total().disk, tree.root().disk());
    }
}

#[test]
fn a_cancelled_sum_gives_nothing() {
    let tree = nested::tree(&[nested::file("a", 1)]).unwrap();
    let cancel = Cancel::default();
    cancel.cancel();
    assert!(summarize(&tree, Timestamp::LAST, &cancel).is_none());
}
