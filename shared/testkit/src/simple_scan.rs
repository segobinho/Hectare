//! Varredura simples: uma thread, uma pasta por vez, sem otimização.
//!
//! É a segunda opinião da varredura de verdade em pastas reais. Só depende da
//! biblioteca padrão.

use crate::reference::{Content, Leaf, LeafKind, Model, Node, Reading};
use std::{
    fs::{self, Metadata},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

/// Lê tudo que está dentro de `root`.
///
/// Pastas que não puderem ser lidas ficam marcadas como lidas em parte.
#[must_use]
pub fn simple_scan(root: &Path) -> Model {
    let mut model = Model::new(Reading::Full);
    let volume = fs::metadata(root).ok().map(|root| volume_of(&root));
    let mut pending: Vec<(usize, PathBuf)> = vec![(0, root.to_path_buf())];
    while let Some((parent, path)) = pending.pop() {
        let Ok(entries) = fs::read_dir(&path) else {
            model.set_reading(parent, Reading::Partial);
            continue;
        };
        for entry in entries {
            let Ok(entry) = entry else {
                model.set_reading(parent, Reading::Partial);
                continue;
            };
            let Ok(metadata) = fs::symlink_metadata(entry.path()) else {
                model.set_reading(parent, Reading::Partial);
                continue;
            };
            let name = entry.file_name().as_encoded_bytes().to_vec();
            if metadata.is_dir() && Some(volume_of(&metadata)) == volume {
                let content = Content::Dir(Reading::Full);
                let index = model.push(Node::new(parent, name, content));
                pending.push((index, entry.path()));
            } else {
                model.push(Node::new(parent, name, Content::Leaf(leaf(&metadata))));
            }
        }
    }
    model
}

fn leaf(metadata: &Metadata) -> Leaf {
    let kind = if metadata.is_file() {
        LeafKind::File
    } else if metadata.is_symlink() || metadata.is_dir() {
        LeafKind::Link
    } else {
        LeafKind::Other
    };
    let modified = metadata.modified().ok();
    let seconds = modified.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    let sized = kind == LeafKind::File || metadata.is_symlink();
    Leaf {
        kind,
        disk: if sized { disk_size(metadata) } else { 0 },
        logical: if sized { metadata.len() } else { 0 },
        modified: seconds.map_or(0, |time| u32::try_from(time.as_secs()).unwrap_or(0)),
        key: file_key(metadata),
    }
}

#[cfg(unix)]
fn volume_of(metadata: &Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::dev(metadata)
}

/// No Windows, outro volume dentro de uma pasta aparece como link.
#[cfg(not(unix))]
fn volume_of(_: &Metadata) -> u64 {
    0
}

#[cfg(unix)]
fn disk_size(metadata: &Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::blocks(metadata) * 512
}

/// A biblioteca padrão não informa o tamanho em disco no Windows. A estimativa
/// arredonda para blocos de 4 KiB, os mais comuns.
#[cfg(not(unix))]
fn disk_size(metadata: &Metadata) -> u64 {
    metadata.len().div_ceil(4096) * 4096
}

#[cfg(unix)]
fn file_key(metadata: &Metadata) -> Option<u128> {
    use std::os::unix::fs::MetadataExt;
    (metadata.nlink() > 1 && !metadata.is_dir())
        .then(|| (u128::from(metadata.dev()) << 64) | u128::from(metadata.ino()))
}

#[cfg(not(unix))]
fn file_key(_: &Metadata) -> Option<u128> {
    None
}
