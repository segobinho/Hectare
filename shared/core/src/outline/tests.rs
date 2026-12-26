use crate::{
    Batch, ByteSize, DirId, EntryKind, Item, ItemPath, NodeId, Timestamp, Tree, TreeBuilder,
};

fn file(disk: u64) -> Item {
    Item::file(ByteSize::new(disk), ByteSize::new(disk))
}

fn add(builder: &mut TreeBuilder, dir: DirId, items: &[(&str, Item)]) {
    let mut batch = Batch::new(dir);
    for (name, item) in items {
        batch.push(name.as_bytes(), *item).unwrap();
    }
    builder.add(&batch).unwrap();
}

/// `/grande` (90 em três arquivos, um deles em `funda`), `/media` (30 em
/// cinquenta) e `/solto` (5).
fn builder() -> TreeBuilder {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let ids = builder.dir_ids();
    let [large, medium, deep] = [(); 3].map(|()| ids.next().unwrap());
    let root = [
        ("grande", Item::dir(large)),
        ("media", Item::dir(medium)),
        ("solto", file(5_000)),
        ("vazio", file(0)),
    ];
    add(&mut builder, DirId::ROOT, &root);
    let inside = [
        ("a.mp4", file(40_000)),
        ("b.jpg", file(30_000)),
        ("funda", Item::dir(deep)),
    ];
    add(&mut builder, large, &inside);
    let date = Timestamp::from_unix(70);
    add(
        &mut builder,
        deep,
        &[("c", file(20_000).with_modified(date))],
    );
    let names: Vec<String> = (0..50).map(|number| format!("{number}.txt")).collect();
    let items: Vec<_> = names.iter().map(|name| (&**name, file(600))).collect();
    add(&mut builder, medium, &items);
    builder
}

/// A soma do conteúdo de cada pasta é o total dela.
fn check_sums(tree: &Tree, folder: NodeId) {
    let children: Vec<_> = tree.children(folder).collect();
    if children.is_empty() {
        return;
    }
    let sum: u64 = children.iter().map(|entry| entry.disk().bytes()).sum();
    assert_eq!(sum, tree.get(folder).unwrap().disk().bytes());
    for child in children {
        check_sums(tree, child.id());
    }
}

#[test]
fn matches_the_finished_tree_when_everything_fits() {
    let mut builder = builder();
    let outline = builder.outline(&ItemPath::root(), 1_000).unwrap();
    check_sums(&outline, outline.root().id());
    let tree = builder.finish().unwrap();
    let root = outline.root();
    assert_eq!(root.disk(), tree.root().disk());
    assert_eq!(root.file_count(), tree.root().file_count());
    for path in [&["grande", "funda", "c"][..], &["media", "7.txt"]] {
        let path = path
            .iter()
            .fold(ItemPath::root(), |path, name| path.child(name.as_bytes()));
        let [short, full] = [&outline, &tree].map(|tree| {
            let entry = tree.get(tree.find(&path).unwrap()).unwrap();
            (
                entry.disk(),
                entry.modified(),
                entry.extension(),
                entry.kind(),
            )
        });
        assert_eq!(short, full);
    }
    // Um item vazio não tem forma no gráfico.
    assert!(outline.find(&ItemPath::root().child(b"vazio")).is_none());
}

#[test]
fn what_does_not_fit_becomes_one_item() {
    for limit in 0..80 {
        let outline = builder().outline(&ItemPath::root(), limit).unwrap();
        assert_eq!(outline.root().disk(), ByteSize::new(125_000), "{limit}");
        assert!(outline.memory().slots <= limit.max(1), "{limit}");
        check_sums(&outline, outline.root().id());
    }
    // A maior pasta abre antes, e a outra mostra só a soma.
    let outline = builder().outline(&ItemPath::root(), 40).unwrap();
    let medium = outline.find(&ItemPath::root().child(b"media")).unwrap();
    let counts: Vec<_> = outline
        .children(medium)
        .map(|entry| entry.left_out())
        .collect();
    let items = counts.iter().flatten().sum::<u32>() + counts.len() as u32 - 1;
    assert_eq!(items, 50);
    assert!(counts.contains(&None));
}

#[test]
fn tiny_items_do_not_take_the_place_of_folders() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let dir = builder.dir_ids().next().unwrap();
    let names: Vec<String> = (0..5_000).map(|number| number.to_string()).collect();
    let mut root: Vec<_> = names.iter().map(|name| (&**name, file(1))).collect();
    root.push(("pasta", Item::dir(dir)));
    add(&mut builder, DirId::ROOT, &root);
    add(&mut builder, dir, &[("x", file(1_000_000))]);
    let outline = builder.outline(&ItemPath::root(), 100).unwrap();
    assert!(
        outline
            .find(&ItemPath::root().child(b"pasta").child(b"x"))
            .is_some()
    );
    let rest = outline.root().id();
    let rest = outline.children(rest).find_map(|entry| entry.left_out());
    assert_eq!(rest, Some(5_000));
}

#[test]
fn starts_at_the_requested_folder() {
    let mut builder = builder();
    let folder = ItemPath::root().child(b"grande");
    let outline = builder.outline(&folder, 100).unwrap();
    assert_eq!(outline.root().name(), b"grande");
    assert_eq!(outline.root().kind(), EntryKind::Dir);
    assert_eq!(outline.root().disk(), ByteSize::new(90_000));
    assert!(outline.find(&ItemPath::root().child(b"funda")).is_some());
    assert!(builder.outline(&folder.child(b"nada"), 100).is_none());
}
