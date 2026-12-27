//! Troca o conteúdo de algumas pastas e mantém o resto da árvore.

use crate::{
    Batch, FileKey, Item, NodeId, Tree, TreeBuilder, TreeError,
    ext::ExtId,
    hardlinks::HardLink,
    node::{DirId, DirInfo, EntryKind, Flags},
    store::Store,
};
use std::collections::{HashMap, HashSet};

#[cfg(test)]
mod tests;

/// O conteúdo novo de algumas pastas de uma árvore pronta.
///
/// Os lotes vão para [`Patch::builder`], como em uma varredura. Uma subpasta
/// que não precisa ser lida vai como [`Item::same_dir`], e a árvore antiga
/// fornece o que está dentro dela. Uma pasta que não receber lote fica como
/// estava.
///
/// A árvore atualizada é escrita de novo, sem as posições dos itens que
/// saíram. Por isso ela não cresce de uma atualização para outra, e os
/// [`NodeId`] antigos não valem para ela.
#[derive(Debug)]
pub struct Patch {
    fresh: TreeBuilder,
    folders: Vec<(NodeId, DirId)>,
    kept: Option<Box<[u8]>>,
}

impl Patch {
    /// Prepara a troca do conteúdo de `folders`, que são itens de `tree`.
    ///
    /// # Errors
    ///
    /// Recusa itens que não existem ou que não são pastas.
    pub fn new(tree: &Tree, folders: &[NodeId]) -> Result<Self, TreeError> {
        let mut fresh = TreeBuilder::new(tree.root().name())?;
        fresh.remember_files();
        let ids = fresh.dir_ids();
        let mut start = Batch::new(fresh.root_dir());
        let mut numbered = Vec::with_capacity(folders.len());
        for &folder in folders {
            let node = tree.store().live(folder).ok_or(TreeError::UnknownItem)?;
            node.dir().ok_or(TreeError::NotADir)?;
            let id = ids.next()?;
            start.push(b"*", Item::dir(id))?;
            numbered.push((folder, id));
        }
        fresh.add(&start)?;
        Ok(Self {
            fresh,
            folders: numbered,
            kept: None,
        })
    }

    /// Mantém o item com este nome nas pastas trocadas, mesmo que ele não
    /// esteja no conteúdo novo. Serve para o que só a leitura completa enxerga.
    pub fn keep(&mut self, name: &[u8]) {
        self.kept = Some(name.into());
    }

    /// Número de cada pasta em [`Self::builder`], na ordem de [`Self::new`].
    pub fn dirs(&self) -> impl Iterator<Item = DirId> {
        self.folders.iter().map(|&(_, dir)| dir)
    }

    /// Quem recebe os lotes.
    pub const fn builder(&mut self) -> &mut TreeBuilder {
        &mut self.fresh
    }

    /// Junta o conteúdo novo ao resto de `tree`, a mesma de [`Self::new`].
    ///
    /// Antes de terminar, [`TreeBuilder::shared_files`] devolve os arquivos
    /// com vários nomes que estão em uma pasta trocada.
    ///
    /// # Errors
    ///
    /// Falha se a árvore passar de um dos limites.
    pub fn apply(mut self, tree: &Tree) -> Result<TreeBuilder, TreeError> {
        // Passa para `remembered` as identidades que o sistema não esclareceu.
        self.fresh.shared_files();
        let (old, fresh) = (tree.store(), &self.fresh.store);
        let mut swapped = HashMap::with_capacity(self.folders.len());
        for &(folder, dir) in &self.folders {
            if let Some(folder) = old.node(folder).dir()
                && fresh.dir(dir).is_read()
            {
                swapped.insert(folder, dir);
            }
        }
        let mut merge = Merge::new(old, fresh);
        // Cada pasta entra nesta fila ao ser copiada, e a própria numeração
        // das pastas novas é a fila.
        let mut next = 0;
        while let Some(&source) = merge.sources.get(next) {
            match source {
                Source::Old(dir) => match swapped.get(&dir) {
                    Some(&new) => merge.swap(next, dir, new, self.kept.as_deref())?,
                    None => merge.fill(next, Origin::Old, dir)?,
                },
                Source::Fresh(dir) => merge.fill(next, Origin::Fresh, dir)?,
                Source::Both { old, new } => {
                    merge.swap(next, old, new, self.kept.as_deref())?;
                }
            }
            next += 1;
        }
        Ok(merge.finish())
    }
}

/// De qual das duas árvores vem um item.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    Old,
    Fresh,
}

/// Onde está o conteúdo de uma pasta da árvore atualizada.
#[derive(Clone, Copy)]
enum Source {
    Old(DirId),
    Fresh(DirId),
    /// A pasta continua, com conteúdo novo.
    Both {
        old: DirId,
        new: DirId,
    },
}

/// A árvore atualizada, enquanto é escrita.
struct Merge<'a> {
    old: &'a Store,
    fresh: &'a Store,
    out: Store,
    /// Na posição do número de cada pasta nova.
    sources: Vec<Source>,
    /// Nomes de arquivos que podem ter outros, e se vieram do conteúdo novo.
    links: Vec<(HardLink, bool)>,
    old_keys: Vec<(NodeId, FileKey)>,
    /// Número novo de cada extensão da árvore antiga que ainda é usada. As que
    /// ninguém mais usa ficam para trás.
    exts: Vec<Option<ExtId>>,
    fresh_keys: Keys,
}

impl<'a> Merge<'a> {
    fn new(old: &'a Store, fresh: &'a Store) -> Self {
        let mut old_keys: Vec<_> = old.links.iter().map(|l| (l.node(), l.key())).collect();
        old_keys.sort_unstable_by_key(|&(node, _)| node);
        let mut out = Store {
            nodes: Default::default(),
            dirs: Default::default(),
            names: Default::default(),
            exts: Default::default(),
            links: Vec::new(),
            identities: Default::default(),
            remembered: Default::default(),
            removed: 0,
        };
        let root = old.node(NodeId::ROOT);
        let mut copied = root.with_dir(DirId::ROOT);
        copied.name = out.names.copy_from(&old.names, root.name);
        out.nodes.push(copied);
        out.dirs.push(DirInfo::unread(NodeId::ROOT));
        Self {
            old,
            fresh,
            out,
            sources: vec![Source::Old(root.dir().unwrap_or(DirId::ROOT))],
            links: Vec::new(),
            old_keys,
            exts: vec![None; old.exts.all().count()],
            fresh_keys: Keys::new(fresh.remembered.iter().map(|(_, key)| key)),
        }
    }

    /// Copia o conteúdo de uma pasta para a de número `number`.
    fn fill(&mut self, number: usize, origin: Origin, dir: DirId) -> Result<(), TreeError> {
        let store = self.store(origin);
        let info = store.dir(dir);
        if !info.is_read() {
            return Ok(());
        }
        let first = self.out.nodes.len();
        let parent = self.out.dirs[number].node().unwrap_or(NodeId::ROOT);
        for child in info.children().map(NodeId) {
            if store.live(child).is_some() {
                self.copy(origin, child, parent)?;
            }
        }
        self.close(number, first)
    }

    /// Escreve o conteúdo novo de uma pasta que estava na árvore.
    fn swap(
        &mut self,
        number: usize,
        old: DirId,
        new: DirId,
        kept: Option<&[u8]>,
    ) -> Result<(), TreeError> {
        let (before, fresh) = (self.old, self.fresh);
        let first = self.out.nodes.len();
        let parent = self.out.dirs[number].node().unwrap_or(NodeId::ROOT);
        let children = || fresh.dir(new).children().map(NodeId);
        let is_same = |child: NodeId| fresh.node(child).flags.has(Flags::SAME);
        let mut dirs: HashMap<&[u8], NodeId> = HashMap::new();
        if kept.is_some() || children().any(is_same) {
            let live = before.dir(old).children().map(NodeId);
            let live = live.filter(|&id| before.live(id).is_some_and(|node| node.dir().is_some()));
            dirs.extend(live.map(|id| (before.name(id), id)));
        }
        let mut is_missing = kept.is_some();
        for child in children() {
            let name = fresh.name(child);
            is_missing &= Some(name) != kept;
            match dirs.get(name) {
                Some(&same) if is_same(child) => {
                    self.copy(Origin::Old, same, parent)?;
                    if let (Some(old), Some(new)) =
                        (before.node(same).dir(), fresh.node(child).dir())
                        && fresh.dir(new).is_read()
                        && let Some(source) = self.sources.last_mut()
                    {
                        *source = Source::Both { old, new };
                    }
                }
                _ => self.copy(Origin::Fresh, child, parent)?,
            }
        }
        if let Some(&stays) = kept.filter(|_| is_missing).and_then(|name| dirs.get(name)) {
            self.copy(Origin::Old, stays, parent)?;
        }
        if let Some(node) = fresh.dir(new).node() {
            let partial = fresh.node(node).flags.has(Flags::PARTIAL);
            let flags = &mut self.out.node_mut(parent).flags;
            flags.set(Flags::PARTIAL, partial);
            flags.set(Flags::IGNORED, false);
        }
        self.close(number, first)
    }

    /// Registra os itens escritos a partir de `first` como o conteúdo de uma
    /// pasta.
    fn close(&mut self, number: usize, first: usize) -> Result<(), TreeError> {
        let last = self.out.nodes.len();
        // O maior índice de 32 bits fica livre, porque significa "nenhum".
        if last >= u32::MAX as usize {
            return Err(TreeError::TooManyItems);
        }
        if !self.out.names.fits() {
            return Err(TreeError::TooManyNameBytes);
        }
        self.out.dirs[number].set_children(first as u32, (last - first) as u32);
        Ok(())
    }

    fn copy(&mut self, origin: Origin, id: NodeId, parent: NodeId) -> Result<(), TreeError> {
        let store = self.store(origin);
        let new = NodeId(u32::try_from(self.out.nodes.len()).map_err(|_| TreeError::TooManyItems)?);
        let mut node = *store.node(id);
        node.parent = parent;
        node.name = self.out.names.copy_from(&store.names, node.name);
        let is_linked = node.flags.has(Flags::LINKED);
        for flag in [Flags::SHARED, Flags::LINKED, Flags::SAME] {
            node.flags.set(flag, false);
        }
        if let Some(dir) = node.dir() {
            node = node.with_dir(DirId(self.sources.len() as u32));
            self.sources.push(match origin {
                Origin::Old => Source::Old(dir),
                Origin::Fresh => Source::Fresh(dir),
            });
            self.out.dirs.push(DirInfo::unread(new));
        } else {
            let key = store.remembered.get(id);
            if let Some(key) = key {
                self.out.remembered.set(new, key);
            }
            if node.flags.kind() == EntryKind::File {
                node.ext = self.ext(origin, node.ext, store.name(id));
            }
            match origin {
                Origin::Fresh => {
                    self.links
                        .extend(key.map(|key| (HardLink::new(key, new), true)));
                }
                Origin::Old if is_linked => {
                    let known = self.old_keys.binary_search_by_key(&id, |&(node, _)| node);
                    let key = known.ok().map(|index| self.old_keys[index].1);
                    self.links
                        .extend(key.map(|key| (HardLink::new(key, new), false)));
                }
                Origin::Old => {
                    let key = key.filter(|&key| self.fresh_keys.contains(key));
                    self.links
                        .extend(key.map(|key| (HardLink::new(key, new), false)));
                }
            }
        }
        self.out.nodes.push(node);
        Ok(())
    }

    fn ext(&mut self, origin: Origin, ext: ExtId, name: &[u8]) -> ExtId {
        let known = match origin {
            // Agora pode haver lugar para uma extensão que não coube.
            Origin::Old if ext != ExtId::OTHER => &mut self.exts[ext.index()],
            _ => return self.out.exts.intern(name),
        };
        *known.get_or_insert_with(|| self.out.exts.intern(name))
    }

    fn finish(mut self) -> TreeBuilder {
        self.links.sort_unstable_by_key(|&(link, _)| link);
        let mut unconfirmed = Vec::new();
        for names in self.links.chunk_by(|(a, _), (b, _)| a.key() == b.key()) {
            let links = names.iter().map(|&(link, _)| link);
            if names.len() > 1 {
                self.out.links.extend(links.clone());
            }
            let known = names_of(self.old, names[0].0.key());
            let is_new = known.is_empty() && names.len() == 1;
            // Uma mudança feita por um nome só é avisada na pasta dele. Se
            // esse nome saiu em seguida, os outros ainda têm o valor antigo.
            let changed = names.iter().any(|&(_, is_fresh)| is_fresh) || known.len() != names.len();
            if changed && !is_new {
                unconfirmed.extend(links);
            }
        }
        TreeBuilder::updated(self.out, unconfirmed)
    }

    const fn store(&self, origin: Origin) -> &'a Store {
        match origin {
            Origin::Old => self.old,
            Origin::Fresh => self.fresh,
        }
    }
}

/// Nomes que um arquivo com vários tinha. A lista da árvore pronta está em
/// ordem de identidade.
fn names_of(store: &Store, key: FileKey) -> &[HardLink] {
    let start = store.links.partition_point(|link| link.key() < key);
    let links = &store.links[start..];
    let end = links.partition_point(|link| link.key() == key);
    &links[..end]
}

/// Identidades que estão no conteúdo novo.
///
/// Todo arquivo da árvore é procurado aqui, e quase nenhum está. Um mapa de
/// bits pequeno responde sozinho na maioria das vezes.
struct Keys {
    marks: Vec<u64>,
    keys: HashSet<FileKey>,
}

impl Keys {
    fn new(keys: impl Iterator<Item = FileKey>) -> Self {
        let keys: HashSet<_> = keys.collect();
        let mut marks = vec![0; (keys.len() / 4).next_power_of_two()];
        for &key in &keys {
            let (word, bit) = Self::place(key, marks.len());
            marks[word] |= bit;
        }
        Self { marks, keys }
    }

    fn contains(&self, key: FileKey) -> bool {
        let (word, bit) = Self::place(key, self.marks.len());
        self.marks[word] & bit != 0 && self.keys.contains(&key)
    }

    /// `words` é uma potência de dois.
    const fn place(key: FileKey, words: usize) -> (usize, u64) {
        let mixed = (key.0 as u64 ^ (key.0 >> 64) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        (
            (mixed >> 38) as usize & (words - 1),
            1 << ((mixed >> 32) % 64),
        )
    }
}
