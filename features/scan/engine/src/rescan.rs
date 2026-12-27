//! Relê algumas pastas e atualiza a árvore.

use crate::{
    Control, Options, ScanError, Task,
    follow::Target,
    ignored::{Decision, Ignored, Spot},
    sys::{self, DirReader},
    walker, with_reader,
    worker::{Depth, Job},
};
use hectare_core::{EntryKind, ItemPath, NodeId, Patch, Tree};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

#[cfg(test)]
mod tests;

/// O que precisa ser lido de novo.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// Pastas em que algum item entrou, saiu ou mudou. Das subpastas que a
    /// árvore já tem, nada é lido.
    pub listings: BTreeSet<ItemPath>,
    /// Pastas que precisam ser lidas até o fim.
    pub folders: BTreeSet<ItemPath>,
}

impl Changes {
    /// Quantas pastas podem esperar. Acima disso, ler tudo de novo é melhor que
    /// reler uma por uma.
    pub const LIMIT: usize = 10_000;

    /// Uma pasta e tudo que está dentro dela.
    #[must_use]
    pub fn folder(folder: ItemPath) -> Self {
        Self {
            listings: BTreeSet::new(),
            folders: BTreeSet::from([folder]),
        }
    }

    /// Quantas pastas estão à espera.
    #[must_use]
    pub fn len(&self) -> usize {
        self.listings.len() + self.folders.len()
    }

    /// Indica se não há nada a reler.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Junta outras mudanças a estas.
    pub fn extend(&mut self, other: Self) {
        self.listings.extend(other.listings);
        self.folders.extend(other.folders);
    }
}

/// Relê o que mudou e devolve a árvore atualizada.
///
/// `tree` precisa ter sido lida com [`Options::updatable`], e `options` deve ter
/// as mesmas pastas ignoradas. A leitura é sempre pasta por pasta, sem pedir
/// permissão. Uma pasta que não puder ser aberta continua com o valor antigo.
/// Um endereço que a árvore não tem leva à pasta mais próxima que ela tem.
///
/// Devolve `None` se foi cancelada ou se não havia nada a reler.
///
/// # Errors
///
/// Falha se a raiz não puder ser aberta ou se a árvore passar dos limites.
pub fn rescan(
    tree: &Tree,
    changes: &Changes,
    options: &Options,
    control: &Control,
) -> Result<Option<Tree>, ScanError> {
    let shown = PathBuf::from(sys::os_string(tree.root().name()));
    let (opened, metadata) = crate::open_root(&shown)?;
    let ignored = Ignored::new(&shown, &options.ignored);
    let target = Target {
        shown: &shown,
        ignored: &ignored,
        control,
        updatable: true,
    };
    let folders = Finder::new(tree, &ignored, &opened).find(changes);
    if folders.is_empty() {
        return Ok(None);
    }
    let update = Update {
        tree,
        target,
        folders,
        threads: options.thread_count(),
    };
    with_reader(&opened, &metadata, update)
}

/// Uma pasta da árvore que será relida.
struct Folder {
    id: NodeId,
    path: PathBuf,
    spot: Option<Spot>,
    depth: Depth,
}

struct Update<'a> {
    tree: &'a Tree,
    target: Target<'a>,
    folders: Vec<Folder>,
    threads: usize,
}

impl Task for Update<'_> {
    type Output = Result<Option<Tree>, ScanError>;

    fn run(self, reader: &impl DirReader) -> Self::Output {
        let Self {
            tree,
            target,
            folders,
            threads,
        } = self;
        let ids: Vec<_> = folders.iter().map(|folder| folder.id).collect();
        let mut patch = Patch::new(tree, &ids)?;
        // Só a MFT mostra os itens sem pasta.
        #[cfg(windows)]
        patch.keep(crate::mft::ORPHANS.as_bytes());
        let jobs = patch
            .dirs()
            .zip(folders)
            .map(|(dir, folder)| Job::start(&folder.path, dir, folder.spot, folder.depth))
            .collect();
        walker::read(reader, patch.builder(), target, Some(tree), jobs, threads)?;
        // O que chegou pela metade não serve para trocar o que já se sabia.
        if target.control.is_cancelled() {
            return Ok(None);
        }
        let mut builder = patch.apply(tree)?;
        walker::correct_shared_files(reader, &mut builder, threads, target.control);
        let tree = builder.finish()?;
        Ok((!target.control.is_cancelled()).then_some(tree))
    }
}

/// Acha as pastas na árvore.
struct Finder<'a> {
    tree: &'a Tree,
    ignored: &'a Ignored,
    opened: &'a Path,
    /// As subpastas de cada pasta já visitada. Procurar uma por uma ficaria
    /// lento com milhares de mudanças na mesma pasta.
    dirs: HashMap<NodeId, HashMap<&'a [u8], NodeId>>,
}

/// Aonde um endereço levou.
enum Place {
    /// A própria pasta.
    Exact(NodeId, Option<Spot>),
    /// A pasta mais próxima que a árvore tem, e o endereço dela.
    Above(NodeId, Option<Spot>, ItemPath),
    /// Dentro de uma pasta ignorada.
    Ignored,
}

impl<'a> Finder<'a> {
    fn new(tree: &'a Tree, ignored: &'a Ignored, opened: &'a Path) -> Self {
        Self {
            tree,
            ignored,
            opened,
            dirs: HashMap::new(),
        }
    }

    fn find(mut self, changes: &Changes) -> Vec<Folder> {
        let opened = self.opened;
        let mut found = BTreeMap::new();
        let mut covered: Vec<&ItemPath> = Vec::new();
        for path in &changes.folders {
            // Uma pasta vem antes do que está dentro dela.
            if covered.last().is_some_and(|last| path.is_within(last)) {
                continue;
            }
            covered.push(path);
            match self.locate(path) {
                Place::Exact(id, spot) => {
                    let place = system_path(opened, path);
                    // A pasta pode ter dado lugar a um link, que não é seguido.
                    let is_dir = || fs::symlink_metadata(&place).is_ok_and(|now| now.is_dir());
                    if path.is_root() || is_dir() {
                        found.insert(id, (place, spot, Depth::All));
                    }
                }
                Place::Above(id, spot, above) => {
                    let place = system_path(opened, &above);
                    let listing = (place, spot, Depth::Listing(id));
                    found.entry(id).or_insert(listing);
                }
                Place::Ignored => {}
            }
        }
        let is_covered = |path: &ItemPath| {
            let before = covered.partition_point(|&folder| folder <= path);
            before > 0 && path.is_within(covered[before - 1])
        };
        for path in &changes.listings {
            if is_covered(path) {
                continue;
            }
            let (id, spot, place) = match self.locate(path) {
                Place::Exact(id, spot) => (id, spot, system_path(opened, path)),
                Place::Above(id, spot, above) => (id, spot, system_path(opened, &above)),
                Place::Ignored => continue,
            };
            let listing = (place, spot, Depth::Listing(id));
            found.entry(id).or_insert(listing);
        }
        found
            .into_iter()
            .map(|(id, (path, spot, depth))| Folder {
                id,
                path,
                spot,
                depth,
            })
            .collect()
    }

    fn locate(&mut self, path: &ItemPath) -> Place {
        let tree = self.tree;
        let mut spot = self.ignored.start();
        let mut id = tree.root().id();
        let mut above = ItemPath::root();
        for name in path.names() {
            let dirs = self.dirs.entry(id).or_insert_with(|| {
                let dirs = tree.children(id);
                let dirs = dirs.filter(|entry| entry.kind() == EntryKind::Dir);
                dirs.map(|entry| (entry.name(), entry.id())).collect()
            });
            let next = match self.ignored.decide(spot, name) {
                Decision::Skip => return Place::Ignored,
                Decision::Read(next) => next,
            };
            let found = dirs.get_key_value(name).or_else(|| {
                let real = real_name(&system_path(self.opened, &above).join(sys::os_string(name)))?;
                dirs.get_key_value(real.as_encoded_bytes())
            });
            let Some((name, &found)) = found else {
                return Place::Above(id, spot, above);
            };
            (id, spot) = (found, next);
            above = above.child(name);
        }
        Place::Exact(id, spot)
    }
}

/// Nome que está no disco. Um aviso do Windows pode trazer o nome curto, como
/// `PROGRA~1`, se foi assim que o programa abriu o arquivo.
#[cfg(windows)]
fn real_name(path: &Path) -> Option<OsString> {
    let path = fs::canonicalize(path).ok()?;
    path.file_name().map(OsString::from)
}

#[cfg(not(windows))]
const fn real_name(_: &Path) -> Option<OsString> {
    None
}

fn system_path(opened: &Path, path: &ItemPath) -> PathBuf {
    let mut place = opened.to_path_buf();
    for name in path.names() {
        place.push(sys::os_string(name));
    }
    place
}
