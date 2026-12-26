//! Retrato de uma árvore que ainda está sendo construída.

use crate::{
    ByteSize, ItemPath, NodeId, Timestamp, Tree, TreeBuilder,
    batch::{Content, Item},
    node::{EntryKind, Flags, Node},
    store::Store,
};
use std::{cmp::Reverse, sync::Arc};

#[cfg(test)]
mod tests;

/// Algumas pastas, com os maiores itens de cada uma.
///
/// Os totais só crescem e, no fim, são os mesmos da árvore pronta. A exceção
/// são os arquivos com vários nomes: até [`TreeBuilder::finish`], eles contam
/// uma vez por nome.
#[derive(Clone, Debug, Default)]
pub struct Preview {
    /// As pastas pedidas que já foram encontradas, na mesma ordem.
    pub folders: Vec<PreviewFolder>,
    /// Resumo de uma pasta para o gráfico, se foi pedido.
    pub outline: Option<Outline>,
}

/// O que há em uma pasta, em vários níveis.
#[derive(Clone, Debug)]
pub struct Outline {
    /// Endereço da pasta.
    pub folder: ItemPath,
    /// Árvore com a pasta na raiz, feita por [`TreeBuilder::outline`].
    pub tree: Arc<Tree>,
}

/// Uma pasta de um [`Preview`].
#[derive(Clone, Debug)]
pub struct PreviewFolder {
    /// Endereço da pasta.
    pub path: ItemPath,
    /// Espaço em disco encontrado até agora.
    pub disk: ByteSize,
    /// Os maiores itens, do maior para o menor.
    pub items: Vec<PreviewItem>,
    /// Quantos itens ficaram de fora da lista.
    pub hidden: usize,
}

/// Um item de um [`PreviewFolder`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewItem {
    /// Nome em bytes, como veio do sistema.
    pub name: Box<[u8]>,
    /// Tipo do item.
    pub kind: EntryKind,
    /// Espaço em disco encontrado até agora.
    pub disk: ByteSize,
    /// Arquivos encontrados dentro dele.
    pub files: u32,
    /// Pastas encontradas dentro dele.
    pub dirs: u32,
    /// Data mais recente encontrada.
    pub modified: Option<Timestamp>,
    /// A pasta ficou de fora da leitura a pedido.
    pub ignored: bool,
}

impl TreeBuilder {
    /// Mostra o que já chegou de algumas pastas, com até `limit` itens de cada
    /// uma. As que ainda não apareceram ficam de fora.
    ///
    /// Só vale para uma árvore nova. Em [`Tree::edit`](crate::Tree::edit), os
    /// totais ficam certos apenas depois de [`TreeBuilder::finish`].
    #[must_use]
    pub fn preview(&mut self, folders: &[ItemPath], limit: usize) -> Preview {
        self.found.retain(|path, _| folders.contains(path));
        let mut preview = Preview::default();
        for path in folders {
            if let Some(id) = self.locate(path) {
                preview.folders.push(folder(&self.store, path, id, limit));
            }
        }
        preview
    }

    /// Procura uma pasta e lembra onde ela está até o próximo retrato.
    pub(crate) fn locate(&mut self, path: &ItemPath) -> Option<NodeId> {
        if let Some(&id) = self.found.get(path) {
            return Some(id);
        }
        let id = find(&self.store, path)?;
        self.found.insert(path.clone(), id);
        Some(id)
    }
}

fn find(store: &Store, path: &ItemPath) -> Option<NodeId> {
    path.names().try_fold(NodeId::ROOT, |folder, name| {
        let children = store.dir(store.live(folder)?.dir()?).children();
        children
            .map(NodeId)
            .find(|&child| store.live(child).is_some() && store.name(child) == name)
    })
}

fn folder(store: &Store, path: &ItemPath, id: NodeId, limit: usize) -> PreviewFolder {
    let node = store.node(id);
    let children = node.dir().map_or(0..0, |dir| store.dir(dir).children());
    let mut largest: Vec<_> = children
        .map(NodeId)
        .filter_map(|child| Some((Reverse(store.live(child)?.disk), child)))
        .collect();
    let hidden = largest.len().saturating_sub(limit);
    if hidden > 0 {
        // Uma pasta pode ter milhões de itens. Ordenar todos custaria caro.
        largest.select_nth_unstable(limit);
        largest.truncate(limit);
    }
    largest.sort_unstable();
    PreviewFolder {
        path: path.clone(),
        disk: ByteSize::new(node.disk),
        items: largest
            .into_iter()
            .map(|(_, child)| item(store, child))
            .collect(),
        hidden,
    }
}

fn item(store: &Store, id: NodeId) -> PreviewItem {
    let node = store.node(id);
    let (files, dirs, newest) = match node.dir() {
        Some(dir) => {
            let info = store.dir(dir);
            (info.files, info.dirs, info.newest)
        }
        None => (0, 0, node.modified_raw()),
    };
    PreviewItem {
        name: store.name(id).into(),
        kind: node.flags.kind(),
        disk: ByteSize::new(node.disk),
        files,
        dirs,
        modified: Timestamp::from_raw(newest),
        ignored: node.flags.has(Flags::IGNORED),
    }
}

/// O que um lote acrescenta à pasta dele e a todas as de cima.
///
/// As somas param no máximo em vez de falhar, porque são só para mostrar. Quem
/// confere os limites é o cálculo final.
#[derive(Debug, Default)]
pub(crate) struct Growth {
    disk: u64,
    logical: u64,
    files: u32,
    dirs: u32,
    newest: u32,
}

impl Growth {
    pub(crate) fn add(&mut self, item: &Item) {
        match item.content {
            Content::Dir { .. } => self.dirs = self.dirs.saturating_add(1),
            Content::Leaf {
                disk,
                logical,
                modified,
                ..
            } => {
                self.disk = self.disk.saturating_add(disk.bytes());
                self.logical = self.logical.saturating_add(logical.bytes());
                self.files = self.files.saturating_add(1);
                self.newest = self.newest.max(Timestamp::raw(modified));
            }
        }
    }

    /// Sobe de `folder` até a raiz. O custo é o de um acesso por nível, e não
    /// por item.
    pub(crate) fn climb(&self, store: &mut Store, folder: NodeId) {
        let mut id = folder;
        loop {
            let node: &mut Node = store.node_mut(id);
            node.disk = node.disk.saturating_add(self.disk);
            node.logical = node.logical.saturating_add(self.logical);
            let parent = node.parent;
            if let Some(dir) = node.dir() {
                let info = &mut store.dirs[dir.index()];
                info.files = info.files.saturating_add(self.files);
                info.dirs = info.dirs.saturating_add(self.dirs);
                info.newest = info.newest.max(self.newest);
            }
            if id == NodeId::ROOT {
                return;
            }
            id = parent;
        }
    }
}
