//! Totais de cada pasta, em uma única passada.

use crate::{
    TreeError,
    node::{Flags, Node, NodeId},
    store::Store,
};

/// Recalcula os totais de todas as pastas.
///
/// A pasta-mãe sempre vem antes dos filhos. Por isso, do fim para o começo,
/// cada pasta já está completa quando é somada à de cima, sem recursão. Os
/// filhos são vizinhos, e a pasta-mãe só é alterada uma vez por grupo deles.
pub(crate) fn aggregate(store: &mut Store) -> Result<(), TreeError> {
    reset(store);
    let mut end = store.nodes.len();
    while end > 1 {
        let parent = store.nodes[end - 1].parent;
        let mut total = Total::default();
        while end > 1 {
            let child = &store.nodes[end - 1];
            if child.parent != parent {
                break;
            }
            if !child.is_removed() {
                total.add(store, child)?;
            }
            end -= 1;
        }
        total.add_to(store, parent)?;
    }
    Ok(())
}

fn reset(store: &mut Store) {
    for dir in store.dirs.iter_mut() {
        (dir.files, dir.dirs, dir.newest) = (0, 0, 0);
        let Some(id) = dir.node() else { continue };
        let node = &mut store.nodes[id.index()];
        (node.disk, node.logical) = (0, 0);
        node.flags.set(Flags::PARTIAL_BELOW, false);
        if !dir.is_read() {
            node.flags.set(Flags::PARTIAL, true);
        }
    }
}

/// Soma de alguns filhos da mesma pasta.
#[derive(Default)]
struct Total {
    disk: u64,
    logical: u64,
    files: u32,
    dirs: u32,
    newest: u32,
    partial: bool,
}

impl Total {
    fn add(&mut self, store: &Store, child: &Node) -> Result<(), TreeError> {
        if !child.flags.has(Flags::SHARED) {
            self.disk = add_size(self.disk, child.disk)?;
            self.logical = add_size(self.logical, child.logical)?;
        }
        self.partial |= child.flags.has(Flags::PARTIAL) || child.flags.has(Flags::PARTIAL_BELOW);
        let (files, dirs, newest) = match child.dir() {
            Some(dir) => {
                let info = store.dir(dir);
                (info.files, add_count(info.dirs, 1)?, info.newest)
            }
            None => (1, 0, child.modified_raw()),
        };
        self.files = add_count(self.files, files)?;
        self.dirs = add_count(self.dirs, dirs)?;
        self.newest = self.newest.max(newest);
        Ok(())
    }

    fn add_to(&self, store: &mut Store, parent: NodeId) -> Result<(), TreeError> {
        let node = store.node_mut(parent);
        node.disk = add_size(node.disk, self.disk)?;
        node.logical = add_size(node.logical, self.logical)?;
        if self.partial {
            node.flags.set(Flags::PARTIAL_BELOW, true);
        }
        // Só pastas têm filhos.
        if let Some(dir) = node.dir() {
            let total = &mut store.dirs[dir.index()];
            total.files = add_count(total.files, self.files)?;
            total.dirs = add_count(total.dirs, self.dirs)?;
            total.newest = total.newest.max(self.newest);
        }
        Ok(())
    }
}

fn add_size(a: u64, b: u64) -> Result<u64, TreeError> {
    a.checked_add(b).ok_or(TreeError::SizeOverflow)
}

fn add_count(a: u32, b: u32) -> Result<u32, TreeError> {
    a.checked_add(b).ok_or(TreeError::TooManyItems)
}
