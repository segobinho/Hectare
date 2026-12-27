//! Arquivos com mais de um nome, contados uma vez só.

use crate::{
    batch::FileKey,
    node::{Flags, NodeId},
    store::Store,
};
use std::cmp::Ordering;

#[cfg(test)]
mod tests;

/// Um nome de um arquivo que tem vários.
///
/// A chave fica em duas metades porque um `u128` alinharia a estrutura em 32
/// bytes, e não em 24.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct HardLink {
    key: [u64; 2],
    node: NodeId,
}

const _: () = assert!(size_of::<HardLink>() == 24);

impl HardLink {
    pub(crate) const fn new(key: FileKey, node: NodeId) -> Self {
        Self {
            key: [(key.0 >> 64) as u64, key.0 as u64],
            node,
        }
    }

    pub(crate) fn key(&self) -> FileKey {
        FileKey(u128::from(self.key[0]) << 64 | u128::from(self.key[1]))
    }

    pub(crate) const fn node(&self) -> NodeId {
        self.node
    }
}

/// Escolhe, em cada arquivo, o nome que recebe o tamanho: o primeiro em ordem
/// de caminho. Assim o resultado não depende da ordem da varredura.
pub(crate) fn elect(store: &mut Store) {
    let mut links = std::mem::take(&mut store.links);
    links.retain(|link| !store.node(link.node).is_removed());
    links.sort_unstable();
    for names in links.chunk_by(|a, b| a.key == b.key) {
        let first = names
            .iter()
            .map(|link| link.node)
            .min_by(|&a, &b| compare_paths(store, a, b));
        for link in names {
            let shared = Some(link.node) != first;
            let flags = &mut store.node_mut(link.node).flags;
            flags.set(Flags::SHARED, shared);
            flags.set(Flags::LINKED, true);
        }
    }
    store.links = links;
}

/// Compara dois caminhos pasta por pasta, em bytes.
fn compare_paths(store: &Store, a: NodeId, b: NodeId) -> Ordering {
    let (depth_a, depth_b) = (depth(store, a), depth(store, b));
    let mut a_side = climb(store, a, depth_a.saturating_sub(depth_b));
    let mut b_side = climb(store, b, depth_b.saturating_sub(depth_a));
    // Só pastas contêm outros itens, então nenhum dos dois caminhos contém o
    // outro. Eles se separam em algum ponto abaixo da raiz.
    loop {
        let (a_parent, b_parent) = (store.node(a_side).parent, store.node(b_side).parent);
        if a_parent == b_parent {
            let names = store.name(a_side).cmp(store.name(b_side));
            return names.then(a_side.cmp(&b_side));
        }
        (a_side, b_side) = (a_parent, b_parent);
    }
}

fn depth(store: &Store, mut id: NodeId) -> usize {
    let mut depth = 0;
    while id != NodeId::ROOT {
        id = store.node(id).parent;
        depth += 1;
    }
    depth
}

fn climb(store: &Store, mut id: NodeId, levels: usize) -> NodeId {
    for _ in 0..levels {
        id = store.node(id).parent;
    }
    id
}
