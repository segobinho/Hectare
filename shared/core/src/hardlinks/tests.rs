use crate::{Batch, ByteSize, FileKey, Item, Tree, TreeBuilder};

const SIZE: ByteSize = ByteSize::new(100);

/// Um arquivo com três nomes: `raiz/z`, `raiz/b/x` e `raiz/a/deep/y`.
fn three_names() -> Tree {
    let item = Item::file(SIZE, SIZE).with_key(FileKey(7));
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let ids = builder.dir_ids();
    let [a, b, deep] = [(); 3].map(|()| ids.next().unwrap());
    let batches = [
        (
            builder.root_dir(),
            vec![
                (&b"z"[..], item),
                (b"b", Item::dir(b)),
                (b"a", Item::dir(a)),
            ],
        ),
        (b, vec![(b"x", item)]),
        (a, vec![(b"deep", Item::dir(deep))]),
        (deep, vec![(b"y", item)]),
    ];
    for (dir, items) in batches {
        let mut batch = Batch::new(dir);
        for (name, item) in items {
            batch.push(name, item).unwrap();
        }
        builder.add(&batch).unwrap();
    }
    builder.finish().unwrap()
}

/// Caminhos que receberam o tamanho.
fn counted(tree: &Tree) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![tree.root().id()];
    while let Some(dir) = pending.pop() {
        for entry in tree.children(dir) {
            pending.push(entry.id());
            if entry.file_count() == 0 && entry.disk() == SIZE {
                found.push(String::from_utf8(tree.path(entry.id(), b'/').unwrap()).unwrap());
            }
        }
    }
    found
}

#[test]
fn first_path_receives_the_size() {
    let tree = three_names();
    assert_eq!(counted(&tree), ["/a/deep/y"]);
    assert_eq!(tree.root().disk(), SIZE);
    assert_eq!(tree.root().file_count(), 3);
}

#[test]
fn next_path_receives_the_size_when_the_first_is_removed() {
    let mut tree = three_names();
    for expected in ["/b/x", "/z"] {
        let first = tree.sorted_children(
            tree.root().id(),
            crate::SortKey::Name,
            crate::Direction::Ascending,
        )[0]
        .id();
        let mut builder = tree.edit();
        builder.remove(first).unwrap();
        tree = builder.finish().unwrap();
        assert_eq!(counted(&tree), [expected]);
        assert_eq!(tree.root().disk(), SIZE);
    }
}
