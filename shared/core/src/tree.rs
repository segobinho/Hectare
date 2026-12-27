//! Consulta da árvore pronta.

use crate::{
    ByteSize, ExtId, Extension, FileKey, TreeBuilder,
    node::{Attributes, EntryKind, Flags, Node, NodeId, Timestamp},
    store::Store,
};
use std::num::NonZeroUsize;

#[cfg(test)]
mod tests;

/// Árvore de arquivos com os totais calculados.
///
/// Só muda por meio de [`Tree::edit`]. Assim, várias threads podem consultá-la
/// ao mesmo tempo sem trava.
#[derive(Clone, Debug)]
pub struct Tree {
    store: Store,
}

/// Quanto a leitura de uma pasta foi até o fim.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Completeness {
    /// A pasta e tudo abaixo dela foram lidos. Vale também para arquivos.
    Complete,
    /// Esta pasta foi lida, mas alguma abaixo dela não.
    PartialBelow,
    /// Esta pasta não foi lida por completo.
    Partial,
}

/// Memória usada pela árvore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryUse {
    /// Bytes reservados.
    pub bytes: usize,
    /// Itens guardados, contando a raiz e as posições vazias.
    pub slots: usize,
    /// Posições vazias, deixadas por itens removidos.
    pub empty_slots: usize,
}

impl Tree {
    pub(crate) const fn new(store: Store) -> Self {
        Self { store }
    }

    pub(crate) const fn store(&self) -> &Store {
        &self.store
    }

    /// A pasta raiz. O nome dela é o caminho completo.
    #[must_use]
    pub fn root(&self) -> Entry<'_> {
        self.entry(NodeId::ROOT)
    }

    /// Procura um item. Devolve `None` se ele não existe ou foi removido.
    #[must_use]
    pub fn get(&self, id: NodeId) -> Option<Entry<'_>> {
        self.store.live(id).map(|_| self.entry(id))
    }

    /// Conteúdo de uma pasta, na ordem da varredura.
    ///
    /// É vazio se o item não for uma pasta ou não existir.
    pub fn children(&self, id: NodeId) -> impl Iterator<Item = Entry<'_>> {
        self.store
            .live(id)
            .and_then(Node::dir)
            .map_or(0..0, |dir| self.store.dir(dir).children())
            .filter_map(|child| self.get(NodeId(child)))
    }

    /// Todos os itens, em partes de até `size`, para dividir entre threads.
    ///
    /// A ordem é a da varredura. A raiz e as pastas também vêm.
    pub fn parts(
        &self,
        size: NonZeroUsize,
    ) -> impl ExactSizeIterator<Item = impl Iterator<Item = Entry<'_>>> {
        let (count, size) = (self.store.nodes.len(), size.get());
        (0..count.div_ceil(size)).map(move |part| {
            let start = part * size;
            // Cabe em 32 bits: a árvore não passa disso.
            (start..count.min(start + size)).filter_map(|index| self.get(NodeId(index as u32)))
        })
    }

    /// Caminho completo de um item, com `separator` entre as pastas.
    #[must_use]
    pub fn path(&self, id: NodeId, separator: u8) -> Option<Vec<u8>> {
        self.store.live(id)?;
        Some(self.store.path(id, separator))
    }

    /// Extensões que existem na árvore, na ordem de [`ExtId::index`].
    ///
    /// As duas primeiras são [`Extension::None`] e [`Extension::Other`].
    pub fn extensions(&self) -> impl Iterator<Item = Extension<'_>> {
        self.store.exts.all()
    }

    /// Os nomes dos arquivos que têm mais de um, com o mesmo [`FileKey`] em
    /// todos os nomes de um arquivo. Os do mesmo arquivo vêm juntos.
    pub fn linked_files(&self) -> impl Iterator<Item = (FileKey, NodeId)> {
        let links = self.store.links.iter();
        links
            .filter(|link| self.store.live(link.node()).is_some())
            .map(|link| (link.key(), link.node()))
    }

    /// Memória usada e espaço vazio.
    #[must_use]
    pub fn memory(&self) -> MemoryUse {
        MemoryUse {
            bytes: self.store.memory(),
            slots: self.store.nodes.len(),
            empty_slots: self.store.removed,
        }
    }

    /// Reabre a árvore para remover itens. Para reler pastas, use
    /// [`Patch`](crate::Patch).
    ///
    /// Os itens que continuam na árvore mantêm o mesmo [`NodeId`].
    #[must_use]
    pub fn edit(self) -> TreeBuilder {
        TreeBuilder::edit(self.store)
    }

    fn entry(&self, id: NodeId) -> Entry<'_> {
        Entry {
            store: &self.store,
            node: self.store.node(id),
            id,
        }
    }
}

/// Um item da árvore.
#[derive(Clone, Copy, Debug)]
pub struct Entry<'a> {
    store: &'a Store,
    node: &'a Node,
    id: NodeId,
}

impl<'a> Entry<'a> {
    /// Posição na árvore.
    #[must_use]
    pub const fn id(&self) -> NodeId {
        self.id
    }

    /// Pasta que contém o item, ou `None` na raiz.
    #[must_use]
    pub fn parent(&self) -> Option<NodeId> {
        (self.id != NodeId::ROOT).then_some(self.node.parent)
    }

    /// Nome em bytes, como veio do sistema. Pode não ser UTF-8 válido.
    #[must_use]
    pub fn name(&self) -> &'a [u8] {
        self.store.name(self.id)
    }

    /// Tipo do item.
    #[must_use]
    pub const fn kind(&self) -> EntryKind {
        self.node.flags.kind()
    }

    /// Espaço ocupado no disco. É zero se [`Self::is_shared`].
    ///
    /// O total de uma pasta é sempre a soma deste valor nos filhos.
    #[must_use]
    pub fn disk(&self) -> ByteSize {
        self.counted(self.node.disk)
    }

    /// Tamanho do conteúdo. É zero se [`Self::is_shared`].
    #[must_use]
    pub fn logical(&self) -> ByteSize {
        self.counted(self.node.logical)
    }

    /// Data de modificação. Em pastas, a mais recente do conteúdo.
    #[must_use]
    pub fn modified(&self) -> Option<Timestamp> {
        Timestamp::from_raw(match self.node.dir() {
            Some(dir) => self.store.dir(dir).newest,
            None => self.node.modified_raw(),
        })
    }

    /// Extensão, só em arquivos comuns.
    #[must_use]
    pub fn extension(&self) -> Extension<'a> {
        self.store.exts.get(self.node.ext)
    }

    /// Número da extensão, para consultar uma lista feita com
    /// [`Tree::extensions`].
    #[must_use]
    pub const fn extension_id(&self) -> ExtId {
        self.node.ext
    }

    /// Quantos itens que não são pastas existem dentro desta pasta, em
    /// qualquer nível. Um arquivo com vários nomes conta uma vez por nome.
    #[must_use]
    pub fn file_count(&self) -> u32 {
        self.node.dir().map_or(0, |dir| self.store.dir(dir).files)
    }

    /// Quantas pastas existem dentro desta, em qualquer nível.
    #[must_use]
    pub fn dir_count(&self) -> u32 {
        self.node.dir().map_or(0, |dir| self.store.dir(dir).dirs)
    }

    /// Indica que o tamanho já foi contado em outro nome do mesmo arquivo.
    #[must_use]
    pub const fn is_shared(&self) -> bool {
        self.node.flags.has(Flags::SHARED)
    }

    /// Indica que a pasta ficou de fora da leitura a pedido.
    #[must_use]
    pub const fn is_ignored(&self) -> bool {
        self.node.flags.has(Flags::IGNORED)
    }

    /// Quantos itens esta linha soma, em um resumo feito por
    /// [`TreeBuilder::outline`]. Nos itens de verdade, é `None`.
    #[must_use]
    pub fn left_out(&self) -> Option<u32> {
        self.node
            .flags
            .has(Flags::LEFT_OUT)
            .then(|| self.file_count())
    }

    /// O que o arquivo tem de especial. Em pastas, é sempre o padrão.
    #[must_use]
    pub const fn attributes(&self) -> Attributes {
        self.node.flags.attributes()
    }

    /// Indica se a leitura foi até o fim.
    #[must_use]
    pub const fn completeness(&self) -> Completeness {
        if self.node.flags.has(Flags::PARTIAL) {
            Completeness::Partial
        } else if self.node.flags.has(Flags::PARTIAL_BELOW) {
            Completeness::PartialBelow
        } else {
            Completeness::Complete
        }
    }

    fn counted(&self, bytes: u64) -> ByteSize {
        if self.is_shared() {
            ByteSize::ZERO
        } else {
            ByteSize::new(bytes)
        }
    }
}
