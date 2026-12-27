//! Resumo de uma árvore que ainda está sendo construída, para os gráficos.

use crate::{
    ItemPath, NodeId, Tree, TreeBuilder,
    ext::ExtTable,
    identity::Identities,
    names::{NameArena, NamePages},
    node::{DirId, DirInfo, Flags, Node},
    pages::Pages,
    store::Store,
};
use std::{cmp::Reverse, collections::BinaryHeap};

#[cfg(test)]
mod tests;

/// Um item menor que esta parte do que caberia no resumo, se todos fossem
/// iguais, não aparece. Sem isto, uma pasta com um milhão de arquivos pequenos
/// tomaria o lugar das outras.
const SMALLEST: u64 = 8;

impl TreeBuilder {
    /// Resumo de uma pasta, com ela na raiz e no máximo `limit` itens.
    ///
    /// As maiores pastas abrem primeiro. O que fica de fora de cada uma vira um
    /// item só, marcado por [`Entry::left_out`](crate::Entry::left_out). Por
    /// isso, a soma do conteúdo é sempre o total da pasta. Devolve `None` se
    /// ela ainda não apareceu.
    #[must_use]
    pub fn outline(&mut self, folder: &ItemPath, limit: usize) -> Option<Tree> {
        let top = self.locate(folder)?;
        let mut summary = Summary::new(&self.store, top);
        let smallest = self.store.node(top).disk / (limit.max(1) as u64 * SMALLEST);
        let mut pending = BinaryHeap::from([(u64::MAX, Reverse(NodeId::ROOT), top)]);
        while let Some((_, Reverse(copy), folder)) = pending.pop() {
            // Um lugar é do que ficar de fora.
            let room = limit.saturating_sub(summary.store.nodes.len());
            if room < 2 {
                break;
            }
            summary.open(copy, folder, smallest, room - 1, &mut pending);
        }
        Some(Tree::new(summary.store))
    }
}

/// Pastas que ainda podem abrir: tamanho, posição no resumo e na árvore.
type Pending = BinaryHeap<(u64, Reverse<NodeId>, NodeId)>;

struct Summary<'a> {
    from: &'a Store,
    store: Store,
}

impl<'a> Summary<'a> {
    fn new(from: &'a Store, top: NodeId) -> Self {
        let mut summary = Self {
            from,
            store: Store {
                nodes: Pages::default(),
                dirs: Pages::default(),
                names: NamePages::default(),
                exts: ExtTable::default(),
                links: Vec::new(),
                identities: Identities::default(),
                remembered: Identities::default(),
                removed: 0,
            },
        };
        summary.copy(top, NodeId::ROOT);
        summary
    }

    /// Copia um item, sem o conteúdo.
    fn copy(&mut self, id: NodeId, parent: NodeId) -> NodeId {
        let node = self.from.node(id);
        let mut copy = *node;
        copy.parent = parent;
        copy.name = self.store.names.add(self.from.name(id));
        if let Some(dir) = node.dir() {
            let info = self.from.dir(dir);
            copy = self.folder(copy, (info.files, info.dirs, info.newest));
        } else {
            copy.ext = self.store.exts.intern(self.from.name(id));
        }
        self.push(copy)
    }

    fn folder(&mut self, node: Node, (files, dirs, newest): (u32, u32, u32)) -> Node {
        let dir = DirId(self.store.dirs.len() as u32);
        let mut info = DirInfo::unread(NodeId(self.store.nodes.len() as u32));
        (info.files, info.dirs, info.newest) = (files, dirs, newest);
        self.store.dirs.push(info);
        node.with_dir(dir)
    }

    fn push(&mut self, node: Node) -> NodeId {
        let id = NodeId(self.store.nodes.len() as u32);
        self.store.nodes.push(node);
        id
    }

    /// Põe no resumo os maiores itens de `folder`, até `room`, e a soma do resto.
    fn open(
        &mut self,
        copy: NodeId,
        folder: NodeId,
        smallest: u64,
        room: usize,
        pending: &mut Pending,
    ) {
        let from = self.from;
        let Some(dir) = from.node(folder).dir() else {
            return;
        };
        let (mut rest, mut count) = (from.node(folder).disk, 0_u32);
        let mut largest = Vec::new();
        for child in from.dir(dir).children().map(NodeId) {
            match from.live(child) {
                Some(node) if node.disk > 0 && node.disk >= smallest => {
                    largest.push((Reverse(node.disk), child));
                }
                Some(node) if node.disk > 0 => count = count.saturating_add(1),
                _ => {}
            }
        }
        if largest.len() > room {
            largest.select_nth_unstable(room);
            count = count.saturating_add((largest.len() - room) as u32);
            largest.truncate(room);
        }
        if largest.is_empty() && count == 0 {
            return;
        }
        largest.sort_unstable();
        let first = self.store.nodes.len() as u32;
        for (Reverse(disk), child) in largest {
            rest = rest.saturating_sub(disk);
            let id = self.copy(child, copy);
            if from.node(child).dir().is_some() {
                pending.push((disk, Reverse(id), child));
            }
        }
        if count > 0 {
            let node = Node::new_dir(copy, self.store.names.add(b""), DirId::ROOT);
            let mut node = self.folder(node, (count, 0, 0));
            node.disk = rest;
            node.flags.set(Flags::LEFT_OUT, true);
            self.push(node);
        }
        let last = self.store.nodes.len() as u32;
        if let Some(dir) = self.store.node(copy).dir() {
            self.store.dirs[dir.index()].set_children(first, last - first);
        }
    }
}

impl NamePages {
    fn add(&mut self, name: &[u8]) -> u32 {
        let mut one = NameArena::default();
        // Só falha acima de 2 MiB, e o nome já coube uma vez.
        let position = one.push(name).unwrap_or_default();
        self.copy(&one, position)
    }
}
