use super::{Direction, SortKey};
use crate::{Batch, ByteSize, Item, Timestamp, Tree, TreeBuilder};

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
