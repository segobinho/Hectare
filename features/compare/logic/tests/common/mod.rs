//! Árvores para os testes de salvar e de comparar.

#![allow(dead_code, reason = "cada arquivo de teste usa uma parte")]
#![allow(
    clippy::unwrap_used,
    reason = "o Clippy só reconhece como teste as funções com `#[test]`"
)]

use hectare_core::{
    Attributes, Batch, ByteSize, Completeness, Entry, FileKey, Item, Timestamp, Tree, TreeBuilder,
};
use hectare_snapshot::{Details, Info, ReadError, VolumeInfo, read, write};
use hectare_testkit::reference::{Content, Leaf, LeafKind, Model, Reading};
use std::sync::atomic::AtomicBool;

pub fn details() -> Details {
    Details {
        taken: Timestamp::from_unix(1_766_000_000).unwrap(),
        volume: VolumeInfo {
            id: Some(0xABCD_1234),
            space: Some((ByteSize::new(500), ByteSize::new(120))),
        },
    }
}

/// Monta a árvore do modelo, com pastas ignoradas e atributos espalhados.
pub fn build(root: &[u8], model: &Model) -> Tree {
    let mut builder = TreeBuilder::new(root).unwrap();
    let ids = builder.dir_ids();
    let mut pending = vec![(0, builder.root_dir())];
    while let Some((index, dir)) = pending.pop() {
        let Content::Dir(reading) = model.get(index).unwrap().content else {
            panic!("o item {index} não é uma pasta");
        };
        if reading == Reading::Never {
            continue;
        }
        let mut batch = Batch::new(dir);
        if reading == Reading::Partial {
            batch.mark_incomplete();
        }
        for child in model.children(index) {
            let node = model.get(child).unwrap();
            let item = match &node.content {
                Content::Dir(Reading::Never) if child % 2 == 0 => {
                    Item::ignored_dir(ids.next().unwrap())
                }
                Content::Dir(_) => {
                    let id = ids.next().unwrap();
                    pending.push((child, id));
                    Item::dir(id)
                }
                Content::Leaf(leaf) => leaf_item(leaf, child),
            };
            batch.push(&node.name, item).unwrap();
        }
        builder.add(&batch).unwrap();
    }
    builder.finish().unwrap()
}

fn leaf_item(leaf: &Leaf, index: usize) -> Item {
    let (disk, logical) = (ByteSize::new(leaf.disk), ByteSize::new(leaf.logical));
    let item = match leaf.kind {
        LeafKind::File => Item::file(disk, logical),
        LeafKind::Link => Item::link(disk, logical),
        LeafKind::Other => Item::other(),
    }
    .with_modified(Timestamp::from_unix(leaf.modified.into()))
    .with_attributes(Attributes {
        online_only: index.is_multiple_of(3),
        compressed: index.is_multiple_of(5),
    });
    match leaf.key {
        Some(key) => item.with_key(FileKey(key)),
        None => item,
    }
}

pub fn saved(tree: &Tree) -> Vec<u8> {
    let mut file = Vec::new();
    write(tree, details(), &mut file).unwrap();
    file
}

pub fn open(file: &[u8]) -> Result<(Info, Tree), ReadError> {
    read(&mut &file[..], &AtomicBool::new(false))
}

/// Tudo o que uma tela pode mostrar de um item, com a posição da pasta-mãe na
/// lista.
type Shown = (
    usize,
    Vec<u8>,
    [u64; 2],
    Option<Timestamp>,
    [u32; 2],
    String,
    bool,
    bool,
    Attributes,
    Completeness,
);

fn shown(parent: usize, entry: &Entry<'_>) -> Shown {
    (
        parent,
        entry.name().to_vec(),
        [entry.disk().bytes(), entry.logical().bytes()],
        entry.modified(),
        [entry.file_count(), entry.dir_count()],
        format!("{:?} {:?}", entry.kind(), entry.extension()),
        entry.is_shared(),
        entry.is_ignored(),
        entry.attributes(),
        entry.completeness(),
    )
}

/// A árvore inteira, item por item, na ordem de cada pasta. Também diz quais
/// nomes são do mesmo arquivo.
pub fn everything(tree: &Tree) -> (Vec<Shown>, Vec<Vec<usize>>) {
    let (mut ids, mut items) = (vec![tree.root().id()], vec![shown(0, &tree.root())]);
    let mut next = 0;
    while let Some(&folder) = ids.get(next) {
        for child in tree.children(folder) {
            ids.push(child.id());
            items.push(shown(next, &child));
        }
        next += 1;
    }
    let mut groups = std::collections::BTreeMap::<_, Vec<_>>::new();
    for (key, id) in tree.linked_files() {
        let at = ids.iter().position(|&other| other == id).unwrap();
        groups.entry(key).or_default().push(at);
    }
    let mut groups: Vec<_> = groups.into_values().collect();
    groups.iter_mut().for_each(|group| group.sort_unstable());
    groups.sort_unstable();
    (items, groups)
}
