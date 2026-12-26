use super::{INTERVAL, Publisher, rest_after};
use crate::Control;
use hectare_core::{Batch, ByteSize, Item, ItemPath, TreeBuilder};
use std::time::{Duration, Instant};

fn tree() -> TreeBuilder {
    let mut tree = TreeBuilder::new(b"/").unwrap();
    let mut batch = Batch::new(tree.root_dir());
    let size = ByteSize::new(7);
    batch.push(b"a", Item::file(size, size)).unwrap();
    tree.add(&batch).unwrap();
    tree
}

#[test]
fn nothing_is_made_until_someone_asks() {
    let control = Control::new();
    let mut publisher = Publisher::new(&control);
    publisher.offer(&mut tree());
    assert!(control.preview().is_none());
    control.follow(vec![ItemPath::root()]);
    publisher.next = Instant::now();
    publisher.offer(&mut tree());
    let preview = control.preview().unwrap();
    assert_eq!(preview.folders[0].disk, ByteSize::new(7));
}

#[test]
fn waits_between_previews() {
    let control = Control::new();
    control.follow(vec![ItemPath::root()]);
    let mut publisher = Publisher::new(&control);
    let mut tree = tree();
    publisher.offer(&mut tree);
    let first = control.preview().unwrap();
    publisher.offer(&mut tree);
    assert!(std::sync::Arc::ptr_eq(&first, &control.preview().unwrap()));
}

#[test]
fn an_expensive_preview_is_followed_by_a_long_rest() {
    assert_eq!(rest_after(Duration::ZERO), INTERVAL);
    let cost = Duration::from_millis(30);
    assert_eq!(rest_after(cost), Duration::from_millis(600));
}

#[test]
fn the_summary_for_a_chart_comes_only_when_asked() {
    let control = Control::new();
    control.follow(vec![ItemPath::root()]);
    Publisher::new(&control).offer(&mut tree());
    assert!(control.preview().unwrap().outline.is_none());
    control.outline(ItemPath::root());
    Publisher::new(&control).offer(&mut tree());
    let preview = control.preview().unwrap();
    let outline = preview.outline.as_ref().unwrap();
    assert_eq!(outline.folder, ItemPath::root());
    assert_eq!(outline.tree.root().disk(), preview.folders[0].disk);
    // Uma pasta que ainda não apareceu não tem resumo.
    control.outline(ItemPath::root().child(b"b"));
    Publisher::new(&control).offer(&mut tree());
    assert!(control.preview().unwrap().outline.is_none());
}
