use super::{Direction, SortKey, compare_names};
use crate::{Batch, ByteSize, Entry, Item, Timestamp, Tree, TreeBuilder};
use proptest::prelude::*;
use std::{cmp::Ordering, collections::BTreeMap};

fn sample() -> Tree {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let dir = builder.dir_ids().next().unwrap();
    let file = |disk, logical, time| {
        Item::file(ByteSize::new(disk), ByteSize::new(logical))
            .with_modified(Timestamp::from_unix(time))
    };
    let mut batch = Batch::new(builder.root_dir());
    for (name, item) in [
        ("c", file(30, 1, 10)),
        ("b", file(10, 3, 30)),
        ("pasta", Item::dir(dir)),
        ("a", file(10, 2, 0)),
    ] {
        batch.push(name.as_bytes(), item).unwrap();
    }
    builder.add(&batch).unwrap();
    let mut inside = Batch::new(dir);
    inside.push(b"x", file(20, 9, 20)).unwrap();
    builder.add(&inside).unwrap();
    builder.finish().unwrap()
}

fn order(key: SortKey, direction: Direction) -> Vec<String> {
    let tree = sample();
    tree.sorted_children(tree.root().id(), key, direction)
        .iter()
        .map(|entry| String::from_utf8(entry.name().to_vec()).unwrap())
        .collect()
}

#[test]
fn sorts_by_each_key() {
    use Direction::{Ascending, Descending};
    for (key, direction, expected) in [
        (SortKey::Disk, Descending, ["c", "pasta", "a", "b"]),
        (SortKey::Logical, Descending, ["pasta", "b", "a", "c"]),
        (SortKey::Name, Ascending, ["a", "b", "c", "pasta"]),
        (SortKey::Name, Descending, ["pasta", "c", "b", "a"]),
        (SortKey::Modified, Ascending, ["a", "c", "pasta", "b"]),
        (SortKey::Items, Descending, ["pasta", "a", "b", "c"]),
    ] {
        assert_eq!(order(key, direction), expected, "{key:?} {direction:?}");
    }
}

#[test]
fn ties_follow_the_name_in_both_directions() {
    assert_eq!(
        order(SortKey::Disk, Direction::Ascending),
        ["a", "b", "pasta", "c"]
    );
    assert_eq!(
        order(SortKey::Disk, Direction::Descending),
        ["c", "pasta", "a", "b"]
    );
}

#[test]
fn upper_case_does_not_come_before_the_rest() {
    let mut names = ["b", "C", "a", "B", "A"];
    names.sort_by(|a, b| compare_names(a.as_bytes(), b.as_bytes()));
    assert_eq!(names, ["A", "a", "B", "b", "C"]);
}

/// A ordem combinada, escrita do jeito mais simples.
fn plain_order(a: &Entry<'_>, b: &Entry<'_>, key: SortKey, direction: Direction) -> Ordering {
    let order = match key {
        SortKey::Disk => a.disk().cmp(&b.disk()),
        SortKey::Logical => a.logical().cmp(&b.logical()),
        SortKey::Name => compare_names(a.name(), b.name()),
        SortKey::Modified => a.modified().cmp(&b.modified()),
        SortKey::Items => Ordering::Equal,
    };
    let order = match direction {
        Direction::Ascending => order,
        Direction::Descending => order.reverse(),
    };
    order.then_with(|| a.name().cmp(b.name()))
}

proptest! {
    #[test]
    fn the_shortcut_gives_the_same_order_as_a_plain_sort(
        start in "[aB]{0,12}",
        // Poucas letras e valores, para que quase tudo empate.
        files in prop::collection::btree_map(
            "[aAbé ]{1,20}",
            (0..3_u64, 0..3_u64, prop::option::of(0..3_i64)),
            0..40,
        ),
    ) {
        let files: BTreeMap<String, _> = files;
        let mut builder = TreeBuilder::new(b"/").unwrap();
        let mut batch = Batch::new(builder.root_dir());
        for (name, (disk, logical, time)) in &files {
            let item = Item::file(ByteSize::new(*disk), ByteSize::new(*logical))
                .with_modified(time.and_then(Timestamp::from_unix));
            batch.push(format!("{start}{name}").as_bytes(), item).unwrap();
        }
        builder.add(&batch).unwrap();
        let tree = builder.finish().unwrap();
        let root = tree.root().id();
        for key in [
            SortKey::Disk, SortKey::Logical, SortKey::Name, SortKey::Modified, SortKey::Items,
        ] {
            for direction in [Direction::Ascending, Direction::Descending] {
                let mut expected: Vec<_> = tree.children(root).collect();
                expected.sort_by(|a, b| plain_order(a, b, key, direction));
                let ids = |list: &[Entry<'_>]| list.iter().map(|entry| entry.id()).collect::<Vec<_>>();
                let sorted = tree.sorted_children(root, key, direction);
                prop_assert_eq!(ids(&sorted), ids(&expected), "{:?} {:?}", key, direction);
            }
        }
    }
}
