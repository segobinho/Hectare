//! Tempo das operações da árvore, com 1 milhão de itens.

#![allow(missing_docs, reason = "o `criterion` gera funções públicas")]

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use hectare_core::{
    Batch, ByteSize, Direction, EntryKind, Item, NodeId, Patch, SortKey, Tree, TreeBuilder,
    TreeError,
};
use hectare_testkit::large::LargeTree;

const ITEMS: usize = 1_000_000;

/// Lotes prontos, para medir só a árvore. Os números de pasta são pedidos na
/// mesma ordem em cada construção, então os lotes servem para todas.
fn batches() -> Result<Vec<Batch>, TreeError> {
    let builder = TreeBuilder::new(b"/")?;
    let issued = builder.dir_ids();
    let mut ids = vec![builder.root_dir()];
    let mut source = LargeTree::new(ITEMS, 42);
    let mut batches = Vec::new();
    let mut inside = Vec::new();
    while let Some(dir) = source.next_dir(|name, item| inside.push((name.to_vec(), item))) {
        let mut batch = Batch::new(ids[dir]);
        for (name, item) in inside.drain(..) {
            let content = if item.dir.is_some() {
                let id = issued.next()?;
                ids.push(id);
                Item::dir(id)
            } else {
                Item::file(ByteSize::new(item.disk), ByteSize::new(item.logical))
            };
            batch.push(&name, content)?;
        }
        batches.push(batch);
    }
    Ok(batches)
}

fn build(batches: &[Batch], dirs: u32) -> Result<TreeBuilder, TreeError> {
    let mut builder = TreeBuilder::new(b"/")?;
    let ids = builder.dir_ids();
    for _ in 0..dirs {
        ids.next()?;
    }
    for batch in batches {
        builder.add(batch)?;
    }
    Ok(builder)
}

/// As primeiras pastas que não têm outras dentro.
fn small_folders(tree: &Tree, count: usize) -> Vec<NodeId> {
    let mut pending = vec![tree.root().id()];
    let mut found = Vec::new();
    while let Some(folder) = pending.pop() {
        let dirs = tree
            .children(folder)
            .filter(|e| e.kind() == EntryKind::Dir)
            .map(|e| e.id());
        let before = pending.len();
        pending.extend(dirs);
        if pending.len() == before {
            found.push(folder);
        }
        if found.len() == count {
            break;
        }
    }
    found
}

fn replace(tree: &Tree, folders: &[NodeId]) -> Result<Tree, TreeError> {
    let mut patch = Patch::new(tree, folders)?;
    let dirs: Vec<_> = patch.dirs().collect();
    for dir in dirs {
        let mut batch = Batch::new(dir);
        batch.push(b"novo", Item::file(ByteSize::new(4096), ByteSize::new(7)))?;
        patch.builder().add(&batch)?;
    }
    patch.apply(tree)?.finish()
}

fn tree(criterion: &mut Criterion) {
    if let Err(error) = measure(criterion) {
        panic!("{error}");
    }
}

fn measure(criterion: &mut Criterion) -> Result<(), TreeError> {
    let batches = batches()?;
    let dirs = batches.len() as u32;
    let tree = build(&batches, dirs)?.finish()?;
    let mut group = criterion.benchmark_group("1 milhão de itens");
    group.sample_size(20);
    group.bench_function("receber os lotes", |bencher| {
        bencher.iter_with_large_drop(|| build(&batches, dirs));
    });
    group.bench_function("somar", |bencher| {
        bencher.iter_batched(
            || tree.clone().edit(),
            TreeBuilder::finish,
            BatchSize::PerIteration,
        );
    });
    // Cem pastas espalhadas, como em uma limpeza grande.
    let folders = tree
        .children(tree.root().id())
        .filter(|e| e.kind() == EntryKind::Dir);
    let removed: Vec<_> = folders
        .take(100)
        .filter_map(|entry| tree.item_path(entry.id()))
        .collect();
    group.bench_function("tirar pastas", |bencher| {
        bencher.iter_with_large_drop(|| tree.without(&removed));
    });
    group.bench_function("espaço que elas liberam", |bencher| {
        bencher.iter(|| tree.freed_by(&tree.find_all(&removed)));
    });
    // Cem pastas pequenas, como quando vários programas gravam ao mesmo tempo.
    let folders = small_folders(&tree, 100);
    let updated = replace(&tree, &folders)?;
    assert!(updated.root().file_count() > tree.root().file_count() / 2);
    group.bench_function("trocar o conteúdo de pastas", |bencher| {
        bencher.iter_with_large_drop(|| replace(&tree, &folders));
    });
    group.finish();

    let mut wide = TreeBuilder::new(b"/")?;
    let mut content = Batch::new(wide.root_dir());
    for index in 0..100_000_u64 {
        let size = ByteSize::new(index.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32);
        content.push(format!("{index:018}").as_bytes(), Item::file(size, size))?;
    }
    wide.add(&content)?;
    let wide = wide.finish()?;
    criterion.bench_function("ordenar 100 mil itens por tamanho", |bencher| {
        bencher
            .iter(|| wide.sorted_children(wide.root().id(), SortKey::Disk, Direction::Descending));
    });
    Ok(())
}

criterion_group!(benches, tree);
criterion_main!(benches);
