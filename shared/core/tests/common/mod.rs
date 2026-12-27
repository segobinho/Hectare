//! Entrega as árvores do `hectare-testkit` ao `hectare-core`.

use hectare_core::{Batch, ByteSize, DirId, FileKey, Item, Timestamp, Tree, TreeBuilder};
use hectare_testkit::{
    generator::{Random, shuffle},
    reference::{Content, Leaf, LeafKind, Model, Reading},
};

/// Como as identidades dos arquivos chegam à árvore.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Keys {
    /// O sistema disse quais arquivos têm outros nomes.
    Shared,
    /// A árvore precisa descobrir.
    Unsure,
}

/// Entrega o conteúdo da pasta `index` e das pastas abaixo dela, em ordem
/// sorteada.
///
/// As subpastas que estão antes da posição `known` já estão na árvore.
pub fn deliver(
    builder: &mut TreeBuilder,
    model: &Model,
    (index, dir): (usize, DirId),
    known: usize,
    random: &mut Random,
    keys: Keys,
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
            // Às vezes a pasta continua em outra parte.
            if random.below(4) == 0 {
                batch.mark_continues();
                builder.add(&batch).unwrap();
                batch = Batch::new(dir);
            }
            let node = model.get(child).unwrap();
            let item = match &node.content {
                // Uma pasta que não mudou também pode ser lida de novo.
                Content::Dir(reading) if child < known || *reading != Reading::Never => {
                    let id = ids.next().unwrap();
                    if child >= known || random.below(3) == 0 {
                        pending.push((child, id));
                    }
                    if known > 0 {
                        Item::same_dir(id)
                    } else {
                        Item::dir(id)
                    }
                }
                Content::Dir(_) => {
                    let id = ids.next().unwrap();
                    pending.push((child, id));
                    Item::dir(id)
                }
                Content::Leaf(leaf) => leaf_item(leaf, keys),
            };
            batch.push(&node.name, item).unwrap();
        }
        builder.add(&batch).unwrap();
    }
}

fn leaf_item(leaf: &Leaf, keys: Keys) -> Item {
    let (disk, logical) = (ByteSize::new(leaf.disk), ByteSize::new(leaf.logical));
    let item = match leaf.kind {
        LeafKind::File => Item::file(disk, logical),
        LeafKind::Link => Item::link(disk, logical),
        LeafKind::Other => Item::other(),
    }
    .with_modified(Timestamp::from_unix(leaf.modified.into()));
    match leaf.key {
        Some(key) if keys == Keys::Shared => item.with_key(FileKey(key)),
        Some(key) => item.with_unsure_key(FileKey(key)),
        None => item,
    }
}

/// Constrói a árvore inteira.
pub fn build(model: &Model, random: &mut Random, keys: Keys) -> Tree {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    builder.remember_files();
    let root = builder.root_dir();
    deliver(&mut builder, model, (0, root), 0, random, keys);
    builder.finish().unwrap()
}
