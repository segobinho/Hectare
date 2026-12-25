use crate::{Batch, ByteSize, EntryKind, Extension, Item, NodeId, Timestamp, Tree, TreeBuilder};

/// `raiz/docs/foto.JPG`, com a raiz informada.
fn sample(root: &[u8]) -> Tree {
    let mut builder = TreeBuilder::new(root).unwrap();
    let docs = builder.dir_ids().next().unwrap();
    let mut batch = Batch::new(builder.root_dir());
    batch.push(b"docs", Item::dir(docs)).unwrap();
    builder.add(&batch).unwrap();
    let mut batch = Batch::new(docs);
    let photo = Item::file(ByteSize::new(4096), ByteSize::new(10));
    let time = Timestamp::from_unix(1_000);
    batch.push(b"foto.JPG", photo.with_modified(time)).unwrap();
    batch
        .push(b"atalho.lnk", Item::link(ByteSize::ZERO, ByteSize::ZERO))
        .unwrap();
    batch.push(b"tubo.x", Item::other()).unwrap();
    builder.add(&batch).unwrap();
    builder.finish().unwrap()
}

fn photo(tree: &Tree) -> NodeId {
    let docs = tree.children(tree.root().id()).next().unwrap().id();
    tree.children(docs).next().unwrap().id()
}

#[test]
fn path_never_doubles_the_separator() {
    for (root, separator, expected) in [
        (&b"C:\\"[..], b'\\', &b"C:\\docs\\foto.JPG"[..]),
        (b"D:\\fotos", b'\\', b"D:\\fotos\\docs\\foto.JPG"),
        (b"/", b'/', b"/docs/foto.JPG"),
        (b"/home", b'/', b"/home/docs/foto.JPG"),
    ] {
        let tree = sample(root);
        assert_eq!(tree.path(photo(&tree), separator).unwrap(), expected);
        assert_eq!(tree.path(tree.root().id(), separator).unwrap(), root);
    }
}

#[test]
fn entry_keeps_what_the_scan_informed() {
    let tree = sample(b"/");
    let photo = tree.get(photo(&tree)).unwrap();
    assert_eq!(photo.name(), b"foto.JPG");
    assert_eq!(photo.kind(), EntryKind::File);
    assert_eq!(photo.disk(), ByteSize::new(4096));
    assert_eq!(photo.logical(), ByteSize::new(10));
    assert_eq!(photo.modified().map(Timestamp::unix), Some(1_000));
    assert_eq!(photo.extension(), Extension::Known(b"jpg"));
    assert_eq!((photo.file_count(), photo.dir_count()), (0, 0));
}

#[test]
fn folder_shows_totals_and_the_newest_date() {
    let tree = sample(b"/");
    let root = tree.root();
    assert_eq!(root.kind(), EntryKind::Dir);
    assert_eq!(root.parent(), None);
    assert_eq!(root.modified(), Timestamp::from_unix(1_000));
    assert_eq!((root.file_count(), root.dir_count()), (3, 1));
    assert_eq!(root.extension(), Extension::None);
}

#[test]
fn extension_numbers_match_the_list() {
    let tree = sample(b"/");
    let extensions: Vec<_> = tree.extensions().collect();
    let expected = [Extension::None, Extension::Other, Extension::Known(b"jpg")];
    assert_eq!(extensions, expected);
    let docs = tree.children(tree.root().id()).next().unwrap();
    for entry in tree.children(docs.id()).chain([docs, tree.root()]) {
        assert_eq!(extensions[entry.extension_id().index()], entry.extension());
    }
}

#[test]
fn only_common_files_have_extension() {
    let tree = sample(b"/");
    let docs = tree.get(photo(&tree)).unwrap().parent().unwrap();
    let others: Vec<_> = tree.children(docs).skip(1).collect();
    assert_eq!(others[0].kind(), EntryKind::Link);
    assert_eq!(others[1].kind(), EntryKind::Other);
    assert!(
        others
            .iter()
            .all(|entry| entry.extension() == Extension::None)
    );
}

#[test]
fn missing_items_have_no_data() {
    let tree = sample(b"/");
    let missing = NodeId(99);
    assert!(tree.get(missing).is_none());
    assert!(tree.path(missing, b'/').is_none());
    assert_eq!(tree.children(missing).count(), 0);
    assert_eq!(tree.children(photo(&tree)).count(), 0);
}

#[test]
fn dates_outside_32_bits_are_ignored() {
    for seconds in [i64::MIN, -1, 0, i64::from(u32::MAX) + 1, i64::MAX] {
        assert_eq!(Timestamp::from_unix(seconds), None);
    }
    let last = i64::from(u32::MAX);
    assert_eq!(Timestamp::from_unix(last).map(Timestamp::unix), Some(last));
}

#[test]
fn folders_ignore_date_and_identity() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let dir = builder.dir_ids().next().unwrap();
    let item = Item::dir(dir)
        .with_modified(Timestamp::from_unix(5))
        .with_key(crate::FileKey(1));
    let mut batch = Batch::new(builder.root_dir());
    batch.push(b"d", item).unwrap();
    builder.add(&batch).unwrap();
    let tree = builder.finish().unwrap();
    assert_eq!(tree.root().modified(), None);
    assert!(tree.store.links.is_empty());
}
