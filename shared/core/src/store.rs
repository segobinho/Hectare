//! Os vetores que formam a árvore, usados na construção e na consulta.

use crate::{
    ext::ExtTable,
    hardlinks::HardLink,
    identity::Identities,
    names::NamePages,
    node::{DirId, DirInfo, Node, NodeId},
    pages::Pages,
};

#[derive(Clone, Debug)]
pub(crate) struct Store {
    pub(crate) nodes: Pages<Node>,
    pub(crate) dirs: Pages<DirInfo>,
    pub(crate) names: NamePages,
    pub(crate) exts: ExtTable,
    pub(crate) links: Vec<HardLink>,
    /// Arquivos que podem ter outros nomes. Vazio na árvore pronta.
    pub(crate) identities: Identities,
    /// Identidade de todos os arquivos, se ela precisa ser lembrada.
    pub(crate) remembered: Identities,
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

    /// Caminho completo de um item, com `separator` entre as pastas.
    pub(crate) fn path(&self, id: NodeId, separator: u8) -> Vec<u8> {
        let mut names = Vec::new();
        let mut current = id;
        while current != NodeId::ROOT {
            names.push(self.name(current));
            current = self.node(current).parent;
        }
        let mut path = self.name(NodeId::ROOT).to_vec();
        for name in names.into_iter().rev() {
            // A raiz pode já terminar com o separador, como em "C:\".
            if path.last() != Some(&separator) {
                path.push(separator);
            }
            path.extend_from_slice(name);
        }
        path
    }

    pub(crate) fn shrink(&mut self) {
        self.nodes.shrink();
        self.dirs.shrink();
        self.names.shrink();
        self.links.shrink_to_fit();
        self.remembered.shrink();
    }

    pub(crate) fn memory(&self) -> usize {
        self.nodes.memory()
            + self.dirs.memory()
            + self.links.capacity() * size_of::<HardLink>()
            + self.names.memory()
            + self.exts.memory()
            + self.remembered.memory()
    }
}
