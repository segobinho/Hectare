//! Árvores grandes, muito fundas e muito largas.

#![allow(
    clippy::unwrap_used,
    reason = "o Clippy só reconhece como teste as funções com `#[test]`"
)]

use hectare_core::{Batch, ByteSize, DirId, Item, Tree, TreeBuilder};
use hectare_testkit::large::LargeTree;

const MB: usize = 1_000_000;

/// Constrói uma árvore de `items` itens e confere os totais e a memória.
fn check(items: usize) {
    let mut source = LargeTree::new(items, 42);
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let issued = builder.dir_ids();
    let mut ids = vec![builder.root_dir()];
    // O gerador só diz de qual pasta são os itens depois de entregá-los.
    let mut inside: Vec<(Vec<u8>, Item)> = Vec::new();
    while let Some(dir) = source.next_dir(|name, item| {
        let content = if item.dir.is_some() {
            let id = issued.next().unwrap();
            ids.push(id);
            Item::dir(id)
        } else {
            Item::file(ByteSize::new(item.disk), ByteSize::new(item.logical))
        };
        inside.push((name.to_vec(), content));
    }) {
        builder.add(&batch(ids[dir], inside.drain(..))).unwrap();
    }
    let tree = builder.finish().unwrap();
    let (root, totals) = (tree.root(), source.totals());
    assert_eq!(root.disk(), ByteSize::new(totals.disk));
    assert_eq!(root.logical(), ByteSize::new(totals.logical));
    assert_eq!(root.file_count() as usize, totals.files);
    assert_eq!(root.dir_count() as usize, totals.dirs);
    assert_eq!(tree.memory().slots, items + 1);

    let bytes = tree.memory().bytes;
    println!("{items} itens: {:.1} MB", bytes as f64 / MB as f64);
    assert!(bytes <= 64 * items, "{bytes} bytes para {items} itens");
}

fn batch(dir: DirId, items: impl IntoIterator<Item = (Vec<u8>, Item)>) -> Batch {
    let mut batch = Batch::new(dir);
    for (name, item) in items {
        batch.push(&name, item).unwrap();
    }
    batch
}

#[test]
fn one_million_items_fit_in_64_mb() {
    check(MB);
}

#[test]
#[ignore = "demorado sem otimização: rode com --release -- --ignored"]
fn five_million_items_are_exact() {
    check(5 * MB);
}

#[test]
#[ignore = "demorado sem otimização: rode com --release -- --ignored"]
fn ten_million_items_are_exact() {
    check(10 * MB);
}

#[test]
fn ten_thousand_nested_folders() {
    const DEPTH: u32 = 10_000;
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let ids = builder.dir_ids();
    let mut dir = builder.root_dir();
    let one = ByteSize::new(1);
    for _ in 0..DEPTH {
        let next = ids.next().unwrap();
        let items = [
            (b"d".to_vec(), Item::dir(next)),
            (b"f".to_vec(), Item::file(one, one)),
        ];
        builder.add(&batch(dir, items)).unwrap();
        dir = next;
    }
    builder.add(&batch(dir, [])).unwrap();
    let tree = builder.finish().unwrap();
    assert_eq!(tree.root().disk(), ByteSize::new(DEPTH.into()));
    assert_eq!(tree.root().dir_count(), DEPTH);

    let mut deepest = tree.root();
    while let Some(child) = tree.children(deepest.id()).next() {
        deepest = child;
    }
    let path = tree.path(deepest.id(), b'/').unwrap();
    assert_eq!(path.len(), DEPTH as usize * 2);

    let top = tree.children(tree.root().id()).next().unwrap().id();
    assert_eq!(remove(tree, top).root().disk(), one);
}

#[test]
fn one_million_files_in_one_folder() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let one = ByteSize::new(1);
    let files = (0..MB).map(|n| (format!("{n:07}").into_bytes(), Item::file(one, one)));
    let content = batch(builder.root_dir(), files);
    builder.add(&content).unwrap();
    let tree = builder.finish().unwrap();
    assert_eq!(tree.root().file_count() as usize, MB);
    let last = tree.children(tree.root().id()).last().unwrap();
    assert_eq!(last.name(), b"0999999");
    let last = last.id();
    assert_eq!(remove(tree, last).root().file_count() as usize, MB - 1);
}

fn remove(tree: Tree, id: hectare_core::NodeId) -> Tree {
    let mut builder = tree.edit();
    builder.remove(id).unwrap();
    builder.finish().unwrap()
}
