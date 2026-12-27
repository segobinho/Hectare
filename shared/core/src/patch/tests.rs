use super::Patch;
use crate::{
    Batch, ByteSize, Completeness, DirId, EntryKind, Extension, FileKey, Item, ItemPath, NodeId,
    SharedFile, Tree, TreeBuilder, TreeError,
};

fn file(size: u64) -> Item {
    Item::file(ByteSize::new(size), ByteSize::new(size))
}

fn batch(dir: DirId, items: &[(&str, Item)]) -> Batch {
    let mut batch = Batch::new(dir);
    for (name, item) in items {
        batch.push(name.as_bytes(), *item).unwrap();
    }
    batch
}

/// Uma raiz com as pastas `a` e `b`, cada uma com o arquivo dado.
fn two_folders(in_a: Item, in_b: Item) -> Tree {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    builder.remember_files();
    let ids = builder.dir_ids();
    let (a, b) = (ids.next().unwrap(), ids.next().unwrap());
    let root = [("a", Item::dir(a)), ("b", Item::dir(b))];
    builder.add(&batch(DirId::ROOT, &root)).unwrap();
    builder.add(&batch(a, &[("x", in_a)])).unwrap();
    builder.add(&batch(b, &[("y", in_b)])).unwrap();
    builder.finish().unwrap()
}

fn at(tree: &Tree, names: &[&str]) -> Option<NodeId> {
    let path = names
        .iter()
        .fold(ItemPath::root(), |path, name| path.child(name.as_bytes()));
    tree.find(&path)
}

/// Troca o conteúdo de uma pasta e devolve os arquivos a conferir.
fn swap(tree: &Tree, names: &[&str], items: &[(&str, Item)]) -> (TreeBuilder, Vec<SharedFile>) {
    let mut patch = Patch::new(tree, &[at(tree, names).unwrap()]).unwrap();
    let dir = patch.dirs().next().unwrap();
    patch.builder().add(&batch(dir, items)).unwrap();
    let mut builder = patch.apply(tree).unwrap();
    let files = builder.shared_files();
    (builder, files)
}

#[test]
fn only_folders_can_be_replaced() {
    let tree = two_folders(file(1), file(2));
    let x = at(&tree, &["a", "x"]).unwrap();
    assert_eq!(Patch::new(&tree, &[x]).unwrap_err(), TreeError::NotADir);
    let missing = [NodeId(99)];
    let error = Patch::new(&tree, &missing).unwrap_err();
    assert_eq!(error, TreeError::UnknownItem);
}

#[test]
fn a_folder_without_new_content_stays() {
    let tree = two_folders(file(1), file(2));
    let folders = [at(&tree, &["a"]).unwrap(), NodeId::ROOT];
    let patch = Patch::new(&tree, &folders).unwrap();
    let tree = patch.apply(&tree).unwrap().finish().unwrap();
    assert_eq!(tree.root().disk(), ByteSize::new(3));
    assert_eq!(tree.root().completeness(), Completeness::Complete);
}

#[test]
fn a_new_subfolder_without_content_is_partial() {
    let tree = two_folders(file(1), file(2));
    let mut patch = Patch::new(&tree, &[at(&tree, &["a"]).unwrap()]).unwrap();
    let dir = patch.dirs().next().unwrap();
    let new = patch.builder().dir_ids().next().unwrap();
    let items = [("n", Item::dir(new))];
    patch.builder().add(&batch(dir, &items)).unwrap();
    let tree = patch.apply(&tree).unwrap().finish().unwrap();
    let new = tree.get(at(&tree, &["a", "n"]).unwrap()).unwrap();
    assert_eq!(new.completeness(), Completeness::Partial);
    assert_eq!(tree.root().completeness(), Completeness::PartialBelow);
}

#[test]
fn a_file_that_gained_a_name_elsewhere_is_counted_once() {
    let only = file(5).with_single_key(FileKey(7));
    let tree = two_folders(only, file(2));
    let with_name = [("y", file(2)), ("z", file(5).with_key(FileKey(7)))];
    let (builder, files) = swap(&tree, &["b"], &with_name);
    assert_eq!(files.len(), 1);
    let tree = builder.finish().unwrap();
    assert_eq!(tree.root().disk(), ByteSize::new(7));

    // O nome antigo continua conhecido quando o novo sai, e precisa ser
    // conferido: o arquivo pode ter mudado pelo outro nome antes.
    let (builder, files) = swap(&tree, &["b"], &[("y", file(2))]);
    assert_eq!(files.len(), 1);
    assert_eq!(builder.path_of(&files[0], b'/'), b"/a/x");
    let tree = builder.finish().unwrap();
    assert_eq!(tree.root().disk(), ByteSize::new(7));
    let (builder, _) = swap(&tree, &["b"], &with_name);
    assert_eq!(builder.finish().unwrap().root().disk(), ByteSize::new(7));
}

#[test]
fn a_shared_file_that_changed_can_be_corrected_in_every_name() {
    let key = |size| file(size).with_unsure_key(FileKey(7));
    let tree = two_folders(key(5), key(5));
    assert_eq!(tree.root().disk(), ByteSize::new(5));
    // O arquivo cresceu, e só a pasta `b` avisou.
    let (mut builder, files) = swap(&tree, &["b"], &[("y", key(9))]);
    assert_eq!(files.len(), 1);
    builder.resize(&files[0], ByteSize::new(9), ByteSize::new(9));
    let tree = builder.finish().unwrap();
    assert_eq!(tree.root().disk(), ByteSize::new(9));
}

#[test]
fn an_unrelated_change_does_not_ask_for_confirmation() {
    let key = file(5).with_unsure_key(FileKey(7));
    let mut builder = TreeBuilder::new(b"/").unwrap();
    builder.remember_files();
    let dir = builder.dir_ids().next().unwrap();
    let root = [("1", key), ("2", key), ("d", Item::dir(dir))];
    builder.add(&batch(DirId::ROOT, &root)).unwrap();
    builder.add(&batch(dir, &[])).unwrap();
    let tree = builder.finish().unwrap();
    let (builder, files) = swap(&tree, &["d"], &[("n", file(1))]);
    assert!(files.is_empty());
    assert_eq!(builder.finish().unwrap().root().disk(), ByteSize::new(6));
}

#[test]
fn the_kept_item_stays_only_while_it_is_missing() {
    let tree = two_folders(file(1), file(2));
    for (new, disk) in [(None, 5), (Some(file(3)), 6)] {
        let mut patch = Patch::new(&tree, &[NodeId::ROOT]).unwrap();
        patch.keep(b"a");
        let dir = patch.dirs().next().unwrap();
        let mut items = vec![("n", file(if new.is_some() { 3 } else { 4 }))];
        items.extend(new.map(|item| ("a", item)));
        patch.builder().add(&batch(dir, &items)).unwrap();
        let tree = patch.apply(&tree).unwrap().finish().unwrap();
        assert_eq!(tree.root().disk(), ByteSize::new(disk));
        assert_eq!(at(&tree, &["b"]), None);
    }
}

#[test]
fn a_folder_that_became_a_file_loses_its_content() {
    let tree = two_folders(file(1), file(2));
    let (builder, _) = swap(&tree, &[], &[("a", file(4))]);
    let tree = builder.finish().unwrap();
    let a = tree.get(at(&tree, &["a"]).unwrap()).unwrap();
    assert_eq!((a.kind(), a.disk()), (EntryKind::File, ByteSize::new(4)));
    assert_eq!(tree.root().dir_count(), 0);
}

#[test]
fn a_subfolder_can_be_kept_replaced_or_unread() {
    let tree = two_folders(file(1), file(2));
    let mut patch = Patch::new(&tree, &[NodeId::ROOT]).unwrap();
    let dir = patch.dirs().next().unwrap();
    let ids = patch.builder().dir_ids();
    let [a, b, c] = [(); 3].map(|()| ids.next().unwrap());
    let items = [
        ("a", Item::same_dir(a)),
        ("b", Item::same_dir(b)),
        ("c", Item::same_dir(c)),
    ];
    patch.builder().add(&batch(dir, &items)).unwrap();
    let content = batch(b, &[("z", file(7))]);
    patch.builder().add(&content).unwrap();
    let tree = patch.apply(&tree).unwrap().finish().unwrap();
    let state = |name| {
        let entry = tree.get(at(&tree, &[name]).unwrap()).unwrap();
        (entry.disk().bytes(), entry.completeness())
    };
    assert_eq!(state("a"), (1, Completeness::Complete));
    assert_eq!(state("b"), (7, Completeness::Complete));
    assert_eq!(state("c"), (0, Completeness::Partial));
    assert_eq!(at(&tree, &["b", "y"]), None);
}

#[test]
fn an_extension_that_nobody_uses_is_forgotten() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let kept = builder.dir_ids().next().unwrap();
    let root = [("a.velha", file(1)), ("fica", Item::dir(kept))];
    builder.add(&batch(DirId::ROOT, &root)).unwrap();
    let inside = [("b.txt", file(1)), ("c", file(1))];
    builder.add(&batch(kept, &inside)).unwrap();
    let mut tree = builder.finish().unwrap();
    for turn in 0..5 {
        let mut patch = Patch::new(&tree, &[tree.root().id()]).unwrap();
        let dir = patch.dirs().next().unwrap();
        let same = patch.builder().dir_ids().next().unwrap();
        let new = format!("a.{turn}");
        let items = [(new.as_str(), file(1)), ("fica", Item::same_dir(same))];
        patch.builder().add(&batch(dir, &items)).unwrap();
        tree = patch.apply(&tree).unwrap().finish().unwrap();
    }
    // As duas primeiras são "sem extensão" e "outras".
    assert_eq!(tree.extensions().count(), 4);
    let extension = |names: &[&str]| {
        let id = at(&tree, names).unwrap();
        tree.get(id).unwrap().extension()
    };
    assert_eq!(extension(&["a.4"]), Extension::Known(b"4"));
    assert_eq!(extension(&["fica", "b.txt"]), Extension::Known(b"txt"));
    assert_eq!(extension(&["fica", "c"]), Extension::None);
}
