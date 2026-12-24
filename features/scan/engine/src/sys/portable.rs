//! Leitura com a biblioteca padrão, para qualquer sistema.

use super::{DirReader, Found, LeafKind, Visit};
use crate::Estimates;
use hectare_core::{FileKey, Timestamp};
use std::{
    fs::{self, DirEntry, Metadata},
    io,
    ops::ControlFlow,
    path::Path,
    time::UNIX_EPOCH,
};

/// Lê pastas com [`fs::read_dir`], sem sair do volume da raiz.
#[derive(Debug)]
pub(crate) struct PortableReader {
    volume: u64,
}

impl PortableReader {
    pub(crate) const ESTIMATES: Estimates = Estimates {
        disk: !cfg!(unix),
        hard_links: !cfg!(unix),
    };

    pub(crate) fn new(root: &Metadata) -> Self {
        Self {
            volume: volume_of(root),
        }
    }

    fn visit(&self, entry: &DirEntry, visit: &mut Visit<'_>) -> ControlFlow<()> {
        let name = &entry.file_name();
        // Não segue links: descreve o próprio item.
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(error) => {
                let name = Some(name.as_os_str());
                return visit(Found::Problem { name, error });
            }
        };
        let kind = metadata.file_type();
        if kind.is_dir() && volume_of(&metadata) == self.volume {
            return visit(Found::Dir { name });
        }
        let (kind, sized) = if kind.is_file() {
            (LeafKind::File, true)
        } else if kind.is_dir() {
            (LeafKind::Link, false)
        } else if kind.is_symlink() {
            (LeafKind::Link, true)
        } else {
            (LeafKind::Other, false)
        };
        visit(Found::Leaf {
            name,
            kind,
            disk: if sized { disk_size(&metadata) } else { 0 },
            logical: if sized { metadata.len() } else { 0 },
            modified: modified(&metadata),
            key: file_key(&metadata),
        })
    }
}

impl DirReader for PortableReader {
    fn read(&self, dir: &Path, visit: &mut Visit<'_>) -> io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let next = match entry {
                Ok(entry) => self.visit(&entry, visit),
                Err(error) => visit(Found::Problem { name: None, error }),
            };
            if next.is_break() {
                break;
            }
        }
        Ok(())
    }
}

fn modified(metadata: &Metadata) -> Option<Timestamp> {
    let time = metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Timestamp::from_unix(i64::try_from(time.as_secs()).ok()?)
}

#[cfg(unix)]
fn volume_of(metadata: &Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::dev(metadata)
}

/// No Windows, outro volume dentro de uma pasta já aparece como link.
#[cfg(not(unix))]
fn volume_of(_: &Metadata) -> u64 {
    0
}

#[cfg(unix)]
fn disk_size(metadata: &Metadata) -> u64 {
    // O sistema conta sempre em blocos de 512 bytes.
    std::os::unix::fs::MetadataExt::blocks(metadata).saturating_mul(512)
}

/// Estimativa: arredonda para blocos de 4 KiB, os mais comuns.
#[cfg(not(unix))]
fn disk_size(metadata: &Metadata) -> u64 {
    let logical = metadata.len();
    logical.checked_next_multiple_of(4096).unwrap_or(logical)
}

/// Só arquivos com mais de um nome precisam de identidade.
#[cfg(unix)]
fn file_key(metadata: &Metadata) -> Option<FileKey> {
    use std::os::unix::fs::MetadataExt;
    (metadata.nlink() > 1 && !metadata.is_dir())
        .then(|| FileKey((u128::from(metadata.dev()) << 64) | u128::from(metadata.ino())))
}

#[cfg(not(unix))]
fn file_key(_: &Metadata) -> Option<FileKey> {
    None
}
