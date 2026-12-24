//! Totais de cada pasta, em uma única passada.

use crate::{
    TreeError,
    node::{Flags, Node},
    store::Store,
};

/// Recalcula os totais de todas as pastas.
///
/// A pasta-mãe sempre vem antes dos filhos. Por isso, do fim para o começo,
/// cada pasta já está completa quando é somada à de cima, sem recursão.
pub(crate) fn aggregate(store: &mut Store) -> Result<(), TreeError> {
    reset(store);
    for index in (1..store.nodes.len()).rev() {
        let child = store.nodes[index];
        if !child.is_removed() {
            add_to_parent(store, &child)?;
        }
    }
    Ok(())
}

fn reset(store: &mut Store) {
    for dir in &mut store.dirs {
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

fn add_to_parent(store: &mut Store, child: &Node) -> Result<(), TreeError> {
    let parent = &mut store.nodes[child.parent.index()];
    if !child.flags.has(Flags::SHARED) {
        parent.disk = add_size(parent.disk, child.disk)?;
        parent.logical = add_size(parent.logical, child.logical)?;
    }
    if child.flags.has(Flags::PARTIAL) || child.flags.has(Flags::PARTIAL_BELOW) {
        parent.flags.set(Flags::PARTIAL_BELOW, true);
    }
    let (files, dirs, newest) = match child.dir() {
        Some(dir) => {
            let info = store.dir(dir);
            (info.files, add_count(info.dirs, 1)?, info.newest)
        }
        None => (1, 0, child.modified_raw()),
    };
    // Só pastas têm filhos.
    if let Some(dir) = store.nodes[child.parent.index()].dir() {
        let total = &mut store.dirs[dir.index()];
        total.files = add_count(total.files, files)?;
        total.dirs = add_count(total.dirs, dirs)?;
        total.newest = total.newest.max(newest);
    }
    Ok(())
}

fn add_size(a: u64, b: u64) -> Result<u64, TreeError> {
    a.checked_add(b).ok_or(TreeError::SizeOverflow)
}

fn add_count(a: u32, b: u32) -> Result<u32, TreeError> {
    a.checked_add(b).ok_or(TreeError::TooManyItems)
}
