//! Casos calculados à mão, porque a referência não tem com quem se comparar.

use super::{Content, Leaf, LeafKind, Model, Node, Path, Reading, Totals};

fn file(size: u64, modified: u32, key: Option<u128>) -> Content {
    Content::Leaf(Leaf {
        kind: LeafKind::File,
        disk: size * 10,
        logical: size,
        modified,
        key,
    })
}

fn path(names: &[&str]) -> Path {
    names.iter().map(|name| name.as_bytes().to_vec()).collect()
}

/// raiz: b (pasta: x = 5, z = 2), a (pasta lida em parte: y = 5, o mesmo de x)
fn sample() -> Model {
    let mut model = Model::new(Reading::Full);
    let b = model.push(Node::new(0, b"b".into(), Content::Dir(Reading::Full)));
    let a = model.push(Node::new(0, b"a".into(), Content::Dir(Reading::Partial)));
    model.push(Node::new(b, b"x".into(), file(5, 100, Some(1))));
    model.push(Node::new(b, b"z".into(), file(2, 50, None)));
    model.push(Node::new(a, b"y".into(), file(5, 100, Some(1))));
    model
}

#[test]
fn counts_a_file_with_two_names_once() {
    let totals = sample().totals();
    let root = Totals {
        disk: 70,
        logical: 7,
        files: 3,
        dirs: 2,
        modified: 100,
        partial_below: true,
        ..Totals::default()
    };
    assert_eq!(totals[&path(&[])], root);
    assert_eq!(totals[&path(&["a"])].logical, 5);
    assert_eq!(totals[&path(&["b"])].logical, 2);
    assert!(totals[&path(&["b", "x"])].shared);
    assert!(!totals[&path(&["a", "y"])].shared);
    assert!(totals[&path(&["a"])].partial);
}

#[test]
fn removing_the_counted_name_moves_the_size() {
    let mut model = sample();
    model.remove(2);
    let totals = model.totals();
    assert_eq!(totals.len(), 4);
    assert_eq!(totals[&path(&["b"])].logical, 7);
    assert!(!totals[&path(&[])].partial_below);
}

#[test]
fn replacing_a_folder_discards_what_was_inside() {
    let mut new = Model::new(Reading::Full);
    let sub = new.push(Node::new(0, b"sub".into(), Content::Dir(Reading::Full)));
    new.push(Node::new(sub, b"n".into(), file(9, 1, None)));
    let mut model = sample();
    model.replace(1, &new);
    let totals = model.totals();
    assert_eq!(totals[&path(&["b"])].logical, 9);
    assert_eq!(totals[&path(&["b", "sub", "n"])].logical, 9);
    assert!(!totals.contains_key(&path(&["b", "x"])));
    assert_eq!(totals[&path(&[])].logical, 14);
}
