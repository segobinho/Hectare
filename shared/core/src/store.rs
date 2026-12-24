//! Os vetores que formam a árvore, usados na construção e na consulta.

use crate::{
    ext::ExtTable,
    hardlinks::HardLink,
    names::NameArena,
    node::{DirId, DirInfo, Node, NodeId},
};

#[derive(Clone, Debug)]
pub(crate) struct Store {
    pub(crate) nodes: Vec<Node>,
    pub(crate) dirs: Vec<DirInfo>,
    pub(crate) names: NameArena,
    pub(crate) exts: ExtTable,
    pub(crate) links: Vec<HardLink>,
    /// Quantas posições de `nodes` estão vazias.
    pub(crate) removed: usize,
}

impl Store {
    pub(crate) fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.index()]
    }

    pub(crate) fn node_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id.index()]
    }

    /// Item que ainda está na árvore.
    pub(crate) fn live(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(id.index()).filter(|node| !node.is_removed())
    }

    pub(crate) fn name(&self, id: NodeId) -> &[u8] {
        self.names.get(self.node(id).name)
    }

    pub(crate) fn dir(&self, id: DirId) -> &DirInfo {
        &self.dirs[id.index()]
    }

    pub(crate) fn shrink(&mut self) {
        self.nodes.shrink_to_fit();
        self.dirs.shrink_to_fit();
        self.names.shrink();
        self.links.shrink_to_fit();
    }

    pub(crate) fn memory(&self) -> usize {
        self.nodes.capacity() * size_of::<Node>()
            + self.dirs.capacity() * size_of::<DirInfo>()
            + self.links.capacity() * size_of::<HardLink>()
            + self.names.memory()
            + self.exts.memory()
    }
}
