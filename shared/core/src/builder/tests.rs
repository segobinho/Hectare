use super::{Limits, TreeBuilder};
use crate::{Attributes, Batch, ByteSize, Completeness, DirId, FileKey, Item, NodeId, TreeError};

const ONE: ByteSize = ByteSize::new(1);

fn file() -> Item {
    Item::file(ONE, ONE)
}

fn batch(dir: DirId, items: &[(&str, Item)]) -> Batch {
    let mut batch = Batch::new(dir);
    for (name, item) in items {
        batch.push(name.as_bytes(), *item).unwrap();
    }
    batch
}

fn small(items: u32, name_bytes: u32) -> TreeBuilder {
    TreeBuilder::with_limits(b"/", Limits { items, name_bytes }).unwrap()
}

/// Confere que o lote é recusado sem alterar nada.
#[track_caller]
fn assert_rejected(builder: &mut TreeBuilder, batch: &Batch, error: TreeError) {
    let before = format!("{:?}", builder.store);
    assert_eq!(builder.add(batch), Err(error));
    assert_eq!(format!("{:?}", builder.store), before);
}

#[test]
fn rejects_a_folder_that_was_not_announced() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let dir = builder.dir_ids().next().unwrap();
    assert_rejected(
        &mut builder,
        &batch(dir, &[("a", file())]),
        TreeError::UnknownDir,
    );
    // Depois que a pasta aparece, o mesmo lote é aceito.
    builder
        .add(&batch(DirId::ROOT, &[("d", Item::dir(dir))]))
        .unwrap();
    builder.add(&batch(dir, &[("a", file())])).unwrap();
    assert_eq!(builder.finish().unwrap().root().disk(), ONE);
}

#[test]
fn rejects_a_repeated_batch() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    // Vale também para pastas vazias.
    let empty = batch(DirId::ROOT, &[]);
    builder.add(&empty).unwrap();
    assert_rejected(&mut builder, &empty, TreeError::DirAlreadyRead);
}

#[test]
fn rejects_folder_numbers_used_twice() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let ids = builder.dir_ids();
    let (a, b) = (ids.next().unwrap(), ids.next().unwrap());
    let twice = batch(
        DirId::ROOT,
        &[
            ("a", Item::dir(a)),
            ("b", Item::dir(b)),
            ("c", Item::dir(a)),
        ],
    );
    assert_rejected(&mut builder, &twice, TreeError::DirIdReused);
    let itself = batch(DirId::ROOT, &[("a", Item::dir(DirId::ROOT))]);
    assert_rejected(&mut builder, &itself, TreeError::DirIdReused);
    builder
        .add(&batch(DirId::ROOT, &[("a", Item::dir(a))]))
        .unwrap();
    assert_rejected(
        &mut builder,
        &batch(a, &[("a", Item::dir(a))]),
        TreeError::DirIdReused,
    );
}

#[test]
fn rejects_folder_numbers_never_issued() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let invented = batch(DirId::ROOT, &[("a", Item::dir(DirId(1)))]);
    assert_rejected(&mut builder, &invented, TreeError::UnknownDir);
}

#[test]
fn stops_at_the_item_limit() {
    let mut builder = small(3, u32::MAX);
    let three = batch(DirId::ROOT, &[("a", file()), ("b", file()), ("c", file())]);
    assert_rejected(&mut builder, &three, TreeError::TooManyItems);
    builder
        .add(&batch(DirId::ROOT, &[("a", file()), ("b", file())]))
        .unwrap();
    assert_eq!(builder.finish().unwrap().memory().slots, 3);
}

#[test]
fn stops_at_the_folder_limit() {
    let ids = small(3, u32::MAX).dir_ids();
    assert_eq!(ids.next(), Ok(DirId(1)));
    assert_eq!(ids.next(), Ok(DirId(2)));
    assert_eq!(ids.next(), Err(TreeError::TooManyItems));
    assert_eq!(ids.next(), Err(TreeError::TooManyItems));
}

#[test]
fn stops_at_the_name_limit() {
    // A raiz ocupa 2 bytes, e "abc" ocupa 4.
    let mut builder = small(10, 5);
    let long = batch(DirId::ROOT, &[("abc", file())]);
    assert_rejected(&mut builder, &long, TreeError::TooManyNameBytes);
    builder.add(&batch(DirId::ROOT, &[("ab", file())])).unwrap();
}

#[test]
fn rejects_empty_names() {
    assert_eq!(TreeBuilder::new(b"").unwrap_err(), TreeError::EmptyName);
    assert_eq!(
        Batch::new(DirId::ROOT).push(b"", file()),
        Err(TreeError::EmptyName)
    );
}

#[test]
fn sum_above_64_bits_is_an_error() {
    let max = ByteSize::new(u64::MAX);
    for (disk, logical) in [(max, ONE), (ONE, max)] {
        let mut builder = TreeBuilder::new(b"/").unwrap();
        let items = [("a", Item::file(disk, logical)), ("b", file())];
        builder.add(&batch(DirId::ROOT, &items)).unwrap();
        assert_eq!(builder.finish().unwrap_err(), TreeError::SizeOverflow);
    }
}

#[test]
fn largest_sum_is_exact() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let almost = ByteSize::new(u64::MAX - 1);
    let items = [("a", Item::file(almost, almost)), ("b", file())];
    builder.add(&batch(DirId::ROOT, &items)).unwrap();
    assert_eq!(
        builder.finish().unwrap().root().disk(),
        ByteSize::new(u64::MAX)
    );
}

#[test]
fn rejects_changes_that_make_no_sense() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    builder.add(&batch(DirId::ROOT, &[("a", file())])).unwrap();
    let tree = builder.finish().unwrap();
    let (root, a) = (
        tree.root().id(),
        tree.children(tree.root().id()).next().unwrap().id(),
    );

    let mut builder = tree.edit();
    assert_eq!(builder.remove(root), Err(TreeError::RootRemoval));
    assert_eq!(builder.reread(a), Err(TreeError::NotADir));
    assert_eq!(builder.remove(NodeId(99)), Err(TreeError::UnknownItem));
    builder.remove(a).unwrap();
    assert_eq!(builder.remove(a), Err(TreeError::UnknownItem));
    assert_eq!(builder.reread(a), Err(TreeError::UnknownItem));

    let tree = builder.finish().unwrap();
    assert!(tree.get(a).is_none());
    assert_eq!(tree.memory().empty_slots, 1);
}

#[test]
fn folder_waiting_for_the_new_content_is_partial() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    builder.add(&batch(DirId::ROOT, &[("a", file())])).unwrap();
    let tree = builder.finish().unwrap();
    assert_eq!(tree.root().completeness(), Completeness::Complete);

    let mut builder = tree.edit();
    builder.reread(NodeId::ROOT).unwrap();
    let tree = builder.finish().unwrap();
    assert_eq!(tree.root().completeness(), Completeness::Partial);
    assert_eq!(tree.root().disk(), ByteSize::ZERO);

    let mut builder = tree.edit();
    let dir = builder.reread(NodeId::ROOT).unwrap();
    builder.add(&batch(dir, &[("b", file())])).unwrap();
    let tree = builder.finish().unwrap();
    assert_eq!(tree.root().completeness(), Completeness::Complete);
    assert_eq!(tree.root().disk(), ONE);
}

#[test]
fn threads_never_receive_the_same_folder_number() {
    let ids = TreeBuilder::new(b"/").unwrap().dir_ids();
    let mut all: Vec<DirId> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..4)
            .map(|_| {
                let ids = ids.clone();
                scope.spawn(move || (0..1_000).map(|_| ids.next().unwrap()).collect::<Vec<_>>())
            })
            .collect();
        threads
            .into_iter()
            .flat_map(|thread| thread.join().unwrap())
            .collect()
    });
    all.sort_unstable();
    assert!(all.into_iter().eq((1..=4_000).map(DirId)));
}

/// Parte de uma pasta que continua no próximo lote.
fn part(dir: DirId, items: &[(&str, Item)]) -> Batch {
    let mut batch = batch(dir, items);
    batch.mark_continues();
    batch
}

#[test]
fn a_folder_can_arrive_in_parts() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let dir = builder.dir_ids().next().unwrap();
    let first = part(DirId::ROOT, &[("a", file()), ("d", Item::dir(dir))]);
    builder.add(&first).unwrap();
    // Enquanto a raiz não termina, a subpasta espera.
    let inside = batch(dir, &[("x", file())]);
    assert_rejected(&mut builder, &inside, TreeError::AnotherDirOpen);
    builder.add(&part(DirId::ROOT, &[])).unwrap();
    let last = batch(DirId::ROOT, &[("b", file())]);
    builder.add(&last).unwrap();
    assert_rejected(&mut builder, &last, TreeError::DirAlreadyRead);
    builder.add(&inside).unwrap();

    let tree = builder.finish().unwrap();
    let names: Vec<_> = tree
        .children(tree.root().id())
        .map(|entry| entry.name())
        .collect();
    assert_eq!(names, [b"a", b"d", b"b"]);
    assert_eq!(tree.root().disk(), ByteSize::new(3));
    assert_eq!(tree.root().completeness(), Completeness::Complete);
}

#[test]
fn one_incomplete_part_makes_the_folder_partial() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let mut first = part(DirId::ROOT, &[("a", file())]);
    first.mark_incomplete();
    builder.add(&first).unwrap();
    builder.add(&batch(DirId::ROOT, &[("b", file())])).unwrap();
    let tree = builder.finish().unwrap();
    assert_eq!(tree.root().completeness(), Completeness::Partial);
}

#[test]
fn a_folder_without_the_last_part_is_partial() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    builder.add(&part(DirId::ROOT, &[("a", file())])).unwrap();
    let tree = builder.finish().unwrap();
    assert_eq!(tree.root().completeness(), Completeness::Partial);
    assert_eq!(tree.root().disk(), ONE);
}

#[test]
fn discarding_an_unfinished_folder_stops_waiting_for_it() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    builder.add(&batch(DirId::ROOT, &[])).unwrap();
    let mut builder = builder.finish().unwrap().edit();
    let root = builder.reread(NodeId::ROOT).unwrap();
    builder.add(&part(root, &[("a", file())])).unwrap();
    let root = builder.reread(NodeId::ROOT).unwrap();
    builder.add(&batch(root, &[("b", file())])).unwrap();
    let tree = builder.finish().unwrap();
    assert_eq!(tree.root().file_count(), 1);
    assert_eq!(tree.root().completeness(), Completeness::Complete);
}

#[test]
fn a_file_with_several_names_can_be_corrected() {
    let old = Item::file(ONE, ONE).with_unsure_key(FileKey(5));
    let new = Item::file(ByteSize::new(8), ByteSize::new(7)).with_unsure_key(FileKey(5));
    let alone = Item::file(ONE, ONE).with_unsure_key(FileKey(6));
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let items = [("b", old), ("a", new), ("c", alone)];
    builder.add(&batch(DirId::ROOT, &items)).unwrap();
    let files = builder.shared_files();
    assert_eq!(files.len(), 1);
    assert_eq!(builder.path_of(&files[0], b'/'), b"/b");
    builder.resize(&files[0], ByteSize::new(4096), ByteSize::new(4000));
    assert!(builder.shared_files().is_empty());
    let tree = builder.finish().unwrap();
    assert_eq!(tree.root().disk(), ByteSize::new(4097));
    assert_eq!(tree.root().logical(), ByteSize::new(4001));
    let shared: Vec<_> = tree
        .children(NodeId::ROOT)
        .map(|entry| entry.is_shared())
        .collect();
    assert_eq!(shared, [true, false, false]);
}

#[test]
fn attributes_stay_with_the_file() {
    let special = Attributes {
        online_only: true,
        compressed: false,
    };
    let items = [("a", file().with_attributes(special)), ("b", file())];
    let mut builder = TreeBuilder::new(b"/").unwrap();
    builder.add(&batch(DirId::ROOT, &items)).unwrap();
    let tree = builder.finish().unwrap();
    let found: Vec<_> = tree
        .children(NodeId::ROOT)
        .map(|entry| entry.attributes())
        .collect();
    assert_eq!(found, [special, Attributes::default()]);
}
