//! Entrega as árvores do `hectare-testkit` ao `hectare-core`.

use hectare_core::{
    Batch, ByteSize, Completeness, DirId, EntryKind, FileKey, Item, Timestamp, Tree, TreeBuilder,
};
use hectare_testkit::{
    generator::{Random, shuffle},
    reference::{Content, Leaf, LeafKind, Model, Path, Reading, Totals},
};
use std::collections::BTreeMap;

/// Entrega o conteúdo da pasta `index` e das pastas abaixo dela, em ordem
/// sorteada.
pub fn deliver(
    builder: &mut TreeBuilder,
    model: &Model,
    index: usize,
    dir: DirId,
    random: &mut Random,
) {
    let ids = builder.dir_ids();
    let mut pending = vec![(index, dir)];
    while !pending.is_empty() {
        let (index, dir) = pending.swap_remove(random.below(pending.len()));
        let Some(Content::Dir(reading)) = model.get(index).map(|node| &node.content) else {
            panic!("o item {index} não é uma pasta");
        };
        if *reading == Reading::Never {
            continue;
        }
        let mut batch = Batch::new(dir);
        if *reading == Reading::Partial {
            batch.mark_incomplete();
        }
        let mut children: Vec<_> = model.children(index).collect();
        shuffle(&mut children, random);
        for child in children {
            let node = model.get(child).unwrap();
            let item = match &node.content {
                Content::Dir(_) => {
                    let id = ids.next().unwrap();
                    pending.push((child, id));
                    Item::dir(id)
                }
                Content::Leaf(leaf) => leaf_item(leaf),
            };
            batch.push(&node.name, item).unwrap();
        }
        builder.add(&batch).unwrap();
    }
}

fn leaf_item(leaf: &Leaf) -> Item {
    let (disk, logical) = (ByteSize::new(leaf.disk), ByteSize::new(leaf.logical));
    let item = match leaf.kind {
        LeafKind::File => Item::file(disk, logical),
        LeafKind::Link => Item::link(disk, logical),
        LeafKind::Other => Item::other(),
    }
    .with_modified(Timestamp::from_unix(leaf.modified.into()));
    match leaf.key {
        Some(key) => item.with_key(FileKey(key)),
        None => item,
    }
}

/// Constrói a árvore inteira.
pub fn build(model: &Model, random: &mut Random) -> Tree {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let root = builder.root_dir();
    deliver(&mut builder, model, 0, root, random);
    builder.finish().unwrap()
}

/// Resultado de cada item, pelo caminho, no formato da referência.
pub fn totals(tree: &Tree) -> BTreeMap<Path, Totals> {
    let mut found = BTreeMap::new();
    let mut pending = vec![(tree.root(), Path::new())];
    while let Some((entry, path)) = pending.pop() {
        for child in tree.children(entry.id()) {
            let mut path = path.clone();
            path.push(child.name().to_vec());
            pending.push((child, path));
        }
        let total = Totals {
            disk: entry.disk().bytes().into(),
            logical: entry.logical().bytes().into(),
            files: entry.file_count(),
            dirs: entry.dir_count(),
            modified: entry.modified().map_or(0, |time| time.unix() as u32),
            shared: entry.is_shared(),
            partial: entry.completeness() == Completeness::Partial,
            // Na consulta, a própria pasta tem prioridade sobre as de baixo.
            partial_below: entry.completeness() == Completeness::PartialBelow,
        };
        assert!(found.insert(path, total).is_none(), "caminho repetido");
    }
    found
}

/// Resultado esperado, com a mesma prioridade usada em [`totals`].
pub fn expected(model: &Model) -> BTreeMap<Path, Totals> {
    let mut totals = model.totals();
    for total in totals.values_mut() {
        total.partial_below &= !total.partial;
    }
    totals
}

/// Confere as regras do modelo que não dependem da referência.
pub fn check_rules(tree: &Tree) {
    let mut reachable = 1;
    let mut pending = vec![tree.root().id()];
    while let Some(dir) = pending.pop() {
        let parent = tree.get(dir).unwrap();
        let children: Vec<_> = tree.children(dir).collect();
        reachable += children.len();
        for child in &children {
            assert_eq!(child.parent(), Some(dir));
            assert!(child.id() > dir, "a pasta-mãe vem antes dos filhos");
            if child.kind() == EntryKind::Dir {
                pending.push(child.id());
            }
        }
        let sum = |sizes: Vec<ByteSize>| ByteSize::checked_sum(sizes).unwrap();
        assert_eq!(
            parent.disk(),
            sum(children.iter().map(|c| c.disk()).collect())
        );
        assert_eq!(
            parent.logical(),
            sum(children.iter().map(|c| c.logical()).collect())
        );
        let partial = children
            .iter()
            .any(|c| c.completeness() != Completeness::Complete);
        assert!(!partial || parent.completeness() != Completeness::Complete);
    }
    let memory = tree.memory();
    assert_eq!(reachable, memory.slots - memory.empty_slots);
}
