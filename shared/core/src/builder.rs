//! Construção e alteração da árvore.

use crate::{
    Batch, ByteSize, FileKey, TreeError, aggregate,
    batch::{Content, DirReading, Item, Key},
    ext::{ExtId, ExtTable},
    hardlinks::{self, HardLink},
    identity::Identities,
    names::{NameArena, NamePages},
    node::{DirId, DirInfo, EntryKind, Flags, Node, NodeId},
    pages::Pages,
    path::ItemPath,
    preview::Growth,
    store::Store,
    tree::Tree,
};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
};

#[cfg(test)]
mod tests;

/// Distribui números de pasta. Pode ser clonado e usado por várias threads.
///
/// Os números só valem para a construção que criou este distribuidor.
#[derive(Clone, Debug)]
pub struct DirIds {
    next: Arc<AtomicU32>,
    limit: u32,
}

impl DirIds {
    fn new(used: u32, limit: u32) -> Self {
        Self {
            next: Arc::new(AtomicU32::new(used)),
            limit,
        }
    }

    /// Reserva o número de uma pasta recém-encontrada.
    ///
    /// # Errors
    ///
    /// Falha quando a árvore já não comportaria mais pastas.
    pub fn next(&self) -> Result<DirId, TreeError> {
        // `Relaxed` basta: só importa que cada número saia uma vez. Quem
        // recebe um lote de outra thread já enxerga os números usados nele.
        self.next
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |next| {
                (next < self.limit).then_some(next + 1)
            })
            .map(DirId)
            .map_err(|_| TreeError::TooManyItems)
    }

    fn has_issued(&self, id: DirId) -> bool {
        id.0 < self.next.load(Ordering::Relaxed)
    }
}

/// Um arquivo com mais de um nome, encontrado por
/// [`TreeBuilder::shared_files`]. Só vale para a construção que o devolveu.
#[derive(Debug)]
pub struct SharedFile {
    /// Nunca é vazio.
    names: Box<[NodeId]>,
}

/// Até onde a árvore cresce. Os testes usam valores menores.
#[derive(Clone, Copy, Debug)]
struct Limits {
    items: u32,
    name_bytes: u32,
}

impl Limits {
    /// O maior índice de 32 bits fica livre, porque significa "nenhum".
    const FULL: Self = Self {
        items: u32::MAX - 1,
        name_bytes: u32::MAX,
    };
}

/// Monta uma árvore a partir de lotes ou altera uma que já existe.
///
/// ```
/// use hectare_core::{Batch, ByteSize, Item, TreeBuilder};
///
/// let mut builder = TreeBuilder::new(b"C:\\")?;
/// let docs = builder.dir_ids().next()?;
///
/// let mut root = Batch::new(builder.root_dir());
/// root.push(b"docs", Item::dir(docs))?;
/// builder.add(&root)?;
///
/// let mut inside = Batch::new(docs);
/// inside.push(b"a.txt", Item::file(ByteSize::new(4096), ByteSize::new(10)))?;
/// builder.add(&inside)?;
///
/// let tree = builder.finish()?;
/// assert_eq!(tree.root().disk(), ByteSize::new(4096));
/// # Ok::<(), hectare_core::TreeError>(())
/// ```
#[derive(Debug)]
pub struct TreeBuilder {
    pub(crate) store: Store,
    ids: DirIds,
    limits: Limits,
    /// Reaproveitado entre lotes, para conferir números repetidos.
    new_dirs: Vec<DirId>,
    /// Pasta entregue em partes que ainda não terminou.
    open: Option<DirId>,
    /// Guarda a identidade de todos os arquivos, e não só a dos repetidos.
    remembers: bool,
    /// Nomes de arquivos que precisam ser conferidos por causa de um
    /// [`Patch`](crate::Patch).
    unconfirmed: Vec<HardLink>,
    /// Pastas já achadas por [`TreeBuilder::preview`].
    pub(crate) found: HashMap<ItemPath, NodeId>,
}

impl TreeBuilder {
    /// Começa uma árvore vazia. `root_path` é o caminho completo da raiz.
    ///
    /// # Errors
    ///
    /// Recusa caminho vazio ou com mais de 2 MiB.
    pub fn new(root_path: &[u8]) -> Result<Self, TreeError> {
        Self::with_limits(root_path, Limits::FULL)
    }

    fn with_limits(root_path: &[u8], limits: Limits) -> Result<Self, TreeError> {
        if root_path.is_empty() {
            return Err(TreeError::EmptyName);
        }
        let mut root = NameArena::default();
        let position = root.push(root_path)?;
        let mut names = NamePages::default();
        let name = names.copy(&root, position);
        let (mut nodes, mut dirs) = (Pages::default(), Pages::default());
        nodes.push(Node::new_dir(NodeId::ROOT, name, DirId::ROOT));
        dirs.push(DirInfo::unread(NodeId::ROOT));
        let store = Store {
            nodes,
            dirs,
            names,
            exts: ExtTable::default(),
            links: Vec::new(),
            identities: Identities::default(),
            remembered: Identities::default(),
            removed: 0,
        };
        Ok(Self::from_store(store, limits))
    }

    fn from_store(store: Store, limits: Limits) -> Self {
        // Cabe: o número de pastas nunca passa do limite de itens.
        let used = store.dirs.len() as u32;
        Self {
            store,
            ids: DirIds::new(used, limits.items),
            limits,
            new_dirs: Vec::new(),
            open: None,
            remembers: false,
            unconfirmed: Vec::new(),
            found: HashMap::new(),
        }
    }

    pub(crate) fn edit(store: Store) -> Self {
        Self::from_store(store, Limits::FULL)
    }

    /// Uma árvore atualizada, com os nomes que ainda precisam ser conferidos.
    pub(crate) fn updated(store: Store, unconfirmed: Vec<HardLink>) -> Self {
        Self {
            unconfirmed,
            remembers: true,
            ..Self::edit(store)
        }
    }

    /// Guarda também a identidade dos arquivos com um nome só.
    ///
    /// Uma árvore que será atualizada por um [`Patch`](crate::Patch) precisa
    /// disso: um arquivo antigo pode ganhar outro nome depois. Custa 4 bytes
    /// por item no NTFS. Precisa ser chamado antes do primeiro lote.
    pub fn remember_files(&mut self) {
        self.remembers = true;
    }

    /// Número da pasta raiz.
    #[must_use]
    pub const fn root_dir(&self) -> DirId {
        DirId::ROOT
    }

    /// Distribuidor de números para as pastas que a varredura encontrar.
    #[must_use]
    pub fn dir_ids(&self) -> DirIds {
        self.ids.clone()
    }

    /// Acrescenta o conteúdo de uma pasta, ou uma parte dele.
    ///
    /// # Errors
    ///
    /// Recusa lote de pasta desconhecida ou já lida, número de pasta repetido
    /// ou de outra construção, lote de outra pasta entre as partes de uma, e
    /// árvore acima dos limites. Nesses casos, nada muda.
    pub fn add(&mut self, batch: &Batch) -> Result<(), TreeError> {
        let continuing = self.open == Some(batch.dir);
        let parent = self.waiting_dir(batch.dir)?;
        let (first, count) = self.room_for(batch.items.len())?;
        self.store
            .names
            .check_room(&batch.names, self.limits.name_bytes)?;
        self.check_new_dirs(&batch.items)?;

        // Daqui em diante nada falha.
        if let Some(last) = self.new_dirs.last() {
            self.store.dirs.grow(last.index() + 1, DirInfo::VACANT);
        }
        let mut growth = Growth::default();
        for (id, (name, item)) in (first..).map(NodeId).zip(&batch.items) {
            growth.add(item);
            let name = self.store.names.copy(&batch.names, *name);
            self.push(id, parent, name, item);
        }
        let info = &mut self.store.dirs[batch.dir.index()];
        let flags = &mut self.store.nodes[parent.index()].flags;
        if continuing {
            info.extend_children(count);
            flags.set(
                Flags::PARTIAL,
                batch.incomplete || flags.has(Flags::PARTIAL),
            );
        } else {
            info.set_children(first, count);
            flags.set(Flags::PARTIAL, batch.incomplete);
        }
        growth.climb(&mut self.store, parent);
        self.open = batch.continues.then_some(batch.dir);
        Ok(())
    }

    /// Tira da árvore um item e tudo que está dentro dele.
    ///
    /// # Errors
    ///
    /// Recusa a raiz e itens que não existem ou que já saíram.
    pub fn remove(&mut self, id: NodeId) -> Result<(), TreeError> {
        let node = *self.store.live(id).ok_or(TreeError::UnknownItem)?;
        if id == NodeId::ROOT {
            return Err(TreeError::RootRemoval);
        }
        if let Some(dir) = node.dir() {
            self.clear(dir);
        }
        self.discard(id);
        Ok(())
    }

    /// Procura os arquivos com mais de um nome entre os que vieram com
    /// [`Item::with_unsure_key`].
    ///
    /// Alguns sistemas só atualizam o tamanho no nome usado para gravar. Quem
    /// varre pode conferir cada arquivo devolvido e corrigir com
    /// [`Self::resize`]. Só os arquivos ainda não procurados são devolvidos.
    pub fn shared_files(&mut self) -> Vec<SharedFile> {
        let unsure = std::mem::take(&mut self.store.identities);
        let mut found = unsure.repeated(&self.store.links);
        if self.remembers {
            self.store.remembered.extend(unsure);
        }
        found.retain(|link| !self.store.node(link.node()).is_removed());
        let mut files = Vec::new();
        let unconfirmed = std::mem::take(&mut self.unconfirmed);
        let same_file = |a: &HardLink, b: &HardLink| a.key() == b.key();
        for names in found
            .chunk_by(same_file)
            .chain(unconfirmed.chunk_by(same_file))
        {
            let names = names.iter().map(HardLink::node).collect();
            files.push(SharedFile { names });
        }
        self.store.links.append(&mut found);
        files
    }

    /// Um dos caminhos de um arquivo, com `separator` entre as pastas.
    #[must_use]
    pub fn path_of(&self, file: &SharedFile, separator: u8) -> Vec<u8> {
        self.store.path(file.names[0], separator)
    }

    /// Corrige o tamanho de um arquivo em todos os nomes dele.
    pub fn resize(&mut self, file: &SharedFile, disk: ByteSize, logical: ByteSize) {
        for &name in &file.names {
            let node = self.store.node_mut(name);
            (node.disk, node.logical) = (disk.bytes(), logical.bytes());
        }
    }

    /// Calcula os totais e entrega a árvore pronta para consulta.
    ///
    /// Pastas que não receberam lote, ou que não receberam a última parte,
    /// ficam marcadas como não lidas por completo.
    ///
    /// # Errors
    ///
    /// Falha se a soma dos tamanhos não couber em 64 bits.
    pub fn finish(mut self) -> Result<Tree, TreeError> {
        if let Some(node) = self.open.and_then(|dir| self.store.dir(dir).node()) {
            let flags = &mut self.store.node_mut(node).flags;
            flags.set(Flags::PARTIAL, true);
        }
        self.shared_files();
        hardlinks::elect(&mut self.store);
        aggregate::aggregate(&mut self.store)?;
        self.store.shrink();
        Ok(Tree::new(self.store))
    }

    /// Item da pasta, se ela estiver à espera de um lote.
    fn waiting_dir(&self, dir: DirId) -> Result<NodeId, TreeError> {
        if self.open.is_some_and(|open| open != dir) {
            return Err(TreeError::AnotherDirOpen);
        }
        let info = self.store.dirs.get(dir.index());
        let info = info.ok_or(TreeError::UnknownDir)?;
        let node = info.node().ok_or(TreeError::UnknownDir)?;
        if info.is_read() && self.open.is_none() {
            return Err(TreeError::DirAlreadyRead);
        }
        Ok(node)
    }

    /// Confere se cabem mais `count` itens. Devolve a posição do primeiro.
    fn room_for(&self, count: usize) -> Result<(u32, u32), TreeError> {
        let first = self.store.nodes.len();
        if count > (self.limits.items as usize).saturating_sub(first) {
            return Err(TreeError::TooManyItems);
        }
        // Os dois cabem, porque a soma não passa do limite de 32 bits.
        Ok((first as u32, count as u32))
    }

    /// Junta em `new_dirs`, em ordem, os números das pastas do lote e confere
    /// se todos estão livres.
    fn check_new_dirs(&mut self, items: &[(u32, Item)]) -> Result<(), TreeError> {
        self.new_dirs.clear();
        self.new_dirs
            .extend(items.iter().filter_map(|(_, item)| match item.content {
                Content::Dir { id, .. } => Some(id),
                Content::Leaf { .. } => None,
            }));
        self.new_dirs.sort_unstable();
        if self.new_dirs.iter().any(|&id| !self.ids.has_issued(id)) {
            return Err(TreeError::UnknownDir);
        }
        let in_use = |id: &DirId| {
            let info = self.store.dirs.get(id.index());
            info.is_some_and(|info| info.node().is_some())
        };
        let repeated = self.new_dirs.windows(2).any(|pair| pair[0] == pair[1]);
        if repeated || self.new_dirs.iter().any(in_use) {
            return Err(TreeError::DirIdReused);
        }
        Ok(())
    }

    fn push(&mut self, id: NodeId, parent: NodeId, name: u32, item: &Item) {
        let node = match item.content {
            Content::Dir { id: dir, reading } => {
                let mut info = DirInfo::unread(id);
                let mut node = Node::new_dir(parent, name, dir);
                match reading {
                    DirReading::Batch => {}
                    DirReading::Ignored => {
                        info.set_children(0, 0);
                        node.flags.set(Flags::IGNORED, true);
                    }
                    DirReading::Same => node.flags.set(Flags::SAME, true),
                }
                self.store.dirs[dir.index()] = info;
                node
            }
            Content::Leaf {
                kind,
                disk,
                logical,
                modified,
                key,
                attributes,
            } => {
                match key {
                    Some(Key::Shared(key)) => {
                        self.store.links.push(HardLink::new(key, id));
                        self.remember(id, key);
                    }
                    Some(Key::Unsure(key)) => self.store.identities.set(id, key),
                    Some(Key::Single(key)) => self.remember(id, key),
                    None => {}
                }
                let ext = match kind {
                    EntryKind::File => self.store.exts.intern(self.store.names.get(name)),
                    _ => ExtId::NONE,
                };
                let sizes = (disk.bytes(), logical.bytes());
                let mut node = Node::new_leaf(parent, name, kind, sizes, modified, ext);
                node.flags.set_attributes(attributes);
                node
            }
        };
        self.store.nodes.push(node);
    }

    fn remember(&mut self, id: NodeId, key: FileKey) {
        if self.remembers {
            self.store.remembered.set(id, key);
        }
    }

    /// Descarta tudo que está dentro de uma pasta, sem recursão, e libera o
    /// número dela e os das pastas de dentro.
    fn clear(&mut self, dir: DirId) {
        let mut pending = vec![dir];
        while let Some(dir) = pending.pop() {
            for child in self.store.dir(dir).children().map(NodeId) {
                let Some(node) = self.store.live(child) else {
                    continue;
                };
                pending.extend(node.dir());
                self.discard(child);
            }
            self.store.dirs[dir.index()] = DirInfo::VACANT;
            // Quem descarta uma pasta pela metade não espera o resto dela.
            self.open = self.open.filter(|&open| open != dir);
        }
    }

    fn discard(&mut self, id: NodeId) {
        self.store.node_mut(id).flags.set(Flags::REMOVED, true);
        self.store.removed += 1;
    }
}
