use super::ItemPath;
use crate::{Batch, ByteSize, Item, TreeBuilder};

fn path(names: &[&str]) -> ItemPath {
    names
        .iter()
        .fold(ItemPath::root(), |path, name| path.child(name.as_bytes()))
}

#[test]
fn goes_down_and_back_up() {
    let photo = path(&["Fotos", "2024", "praia.jpg"]);
    assert_eq!(photo.name(), b"praia.jpg");
    assert_eq!(photo.names().count(), 3);
    assert_eq!(photo.parent(), Some(path(&["Fotos", "2024"])));
    assert_eq!(path(&["Fotos"]).parent(), Some(ItemPath::root()));
    assert_eq!(ItemPath::root().parent(), None);
    assert_eq!(ItemPath::root().names().count(), 0);
}

#[test]
fn a_similar_name_is_not_inside() {
    let photos = path(&["Fotos"]);
    assert!(photos.is_within(&photos));
    assert!(path(&["Fotos", "2024"]).is_within(&photos));
    assert!(photos.is_within(&ItemPath::root()));
    assert!(!path(&["Fotos antigas"]).is_within(&photos));
    assert!(!ItemPath::root().is_within(&photos));
}

#[test]
fn finds_the_same_item_in_a_tree() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let folder = builder.dir_ids().next().unwrap();
    let mut root = Batch::new(builder.root_dir());
    root.push(b"a", Item::dir(folder)).unwrap();
    builder.add(&root).unwrap();
    let mut inside = Batch::new(folder);
    let file = Item::file(ByteSize::new(1), ByteSize::new(1));
    inside.push(b"b", file).unwrap();
    builder.add(&inside).unwrap();
    let tree = builder.finish().unwrap();

    let wanted = path(&["a", "b"]);
    let id = tree.find(&wanted).unwrap();
    assert_eq!(tree.item_path(id), Some(wanted));
    assert_eq!(tree.find(&ItemPath::root()), Some(tree.root().id()));
    assert_eq!(tree.item_path(tree.root().id()), Some(ItemPath::root()));
    assert_eq!(tree.find(&path(&["a", "c"])), None);
    assert_eq!(tree.find(&path(&["a", "b", "c"])), None);
}
