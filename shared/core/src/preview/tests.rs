use super::Preview;
use crate::{Batch, ByteSize, DirId, EntryKind, Item, ItemPath, Patch, Timestamp, TreeBuilder};

fn file(disk: u64) -> Item {
    Item::file(ByteSize::new(disk), ByteSize::new(disk))
}

fn batch(dir: DirId, items: &[(&str, Item)]) -> Batch {
    let mut batch = Batch::new(dir);
    for (name, item) in items {
        batch.push(name.as_bytes(), *item).unwrap();
    }
    batch
}

/// Nome e tamanho de cada item da pasta de número `folder`.
fn shown(preview: &Preview, folder: usize) -> Vec<(String, u64)> {
    preview.folders[folder]
        .items
        .iter()
        .map(|item| {
            let name = String::from_utf8_lossy(&item.name).into_owned();
            (name, item.disk.bytes())
        })
        .collect()
}

#[test]
fn totals_grow_in_every_folder_above() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let ids = builder.dir_ids();
    let (outer, inner) = (ids.next().unwrap(), ids.next().unwrap());
    let root = ItemPath::root();
    let folder = root.child(b"fora");
    let wanted = [root.clone(), folder.clone()];

    assert_eq!(shown(&builder.preview(&wanted, 9), 0), []);
    let first = [("fora", Item::dir(outer)), ("solto", file(5))];
    builder.add(&batch(DirId::ROOT, &first)).unwrap();
    builder
        .add(&batch(
            outer,
            &[("dentro", Item::dir(inner)), ("b", file(1))],
        ))
        .unwrap();
    let preview = builder.preview(&wanted, 9);
    assert_eq!(preview.folders[0].disk, ByteSize::new(6));
    let expected = [("solto".into(), 5), ("fora".into(), 1)];
    assert_eq!(shown(&preview, 0), expected);

    let newest = Timestamp::from_unix(70);
    builder
        .add(&batch(inner, &[("a", file(10).with_modified(newest))]))
        .unwrap();
    let preview = builder.preview(&wanted, 9);
    let expected = [("fora".into(), 11), ("solto".into(), 5)];
    assert_eq!(shown(&preview, 0), expected);
    let outside = &preview.folders[0].items[0];
    assert_eq!((outside.files, outside.dirs), (2, 1));
    assert_eq!((outside.kind, outside.modified), (EntryKind::Dir, newest));
    assert_eq!(preview.folders[1].path, folder);
    assert_eq!(shown(&preview, 1), [("dentro".into(), 10), ("b".into(), 1)]);
}

#[test]
fn keeps_only_the_largest_items() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let names: Vec<String> = (0..50).map(|number| number.to_string()).collect();
    let items: Vec<_> = (0..50_u64)
        .map(|number| (names[number as usize].as_str(), file(number * 7 % 50)))
        .collect();
    builder.add(&batch(DirId::ROOT, &items)).unwrap();
    let preview = builder.preview(&[ItemPath::root()], 3);
    let sizes: Vec<u64> = shown(&preview, 0).iter().map(|item| item.1).collect();
    assert_eq!(sizes, [49, 48, 47]);
    assert_eq!(preview.folders[0].hidden, 47);
}

#[test]
fn a_folder_appears_only_after_it_is_found() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let wanted = [ItemPath::root().child(b"a")];
    assert!(builder.preview(&wanted, 9).folders.is_empty());
    let dir = builder.dir_ids().next().unwrap();
    builder
        .add(&batch(DirId::ROOT, &[("a", Item::dir(dir))]))
        .unwrap();
    assert_eq!(builder.preview(&wanted, 9).folders.len(), 1);
}

#[test]
fn an_ignored_folder_is_empty_and_complete() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let dir = builder.dir_ids().next().unwrap();
    let items = [("fora", Item::ignored_dir(dir)), ("a", file(3))];
    builder.add(&batch(DirId::ROOT, &items)).unwrap();
    assert!(builder.add(&batch(dir, &[("x", file(1))])).is_err());
    assert!(builder.preview(&[ItemPath::root()], 9).folders[0].items[1].ignored);

    let tree = builder.finish().unwrap();
    assert_eq!(tree.root().completeness(), crate::Completeness::Complete);
    assert_eq!(tree.root().disk(), ByteSize::new(3));
    let id = tree.find(&ItemPath::root().child(b"fora")).unwrap();
    assert!(tree.get(id).unwrap().is_ignored());

    // Reler a pasta tira a marca.
    let mut patch = Patch::new(&tree, &[id]).unwrap();
    let dir = patch.dirs().next().unwrap();
    let content = batch(dir, &[("x", file(1))]);
    patch.builder().add(&content).unwrap();
    let tree = patch.apply(&tree).unwrap().finish().unwrap();
    let id = tree.find(&ItemPath::root().child(b"fora")).unwrap();
    assert!(!tree.get(id).unwrap().is_ignored());
    assert_eq!(tree.root().disk(), ByteSize::new(4));
}
