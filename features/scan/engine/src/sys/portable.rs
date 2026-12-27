//! Leitura com a biblioteca padrão, para qualquer sistema.

use super::{DirReader, Found, Leaf, LeafKind, Links, Size, Visit};
use crate::Estimates;
use hectare_core::{Attributes, Timestamp};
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
    pub(crate) fn new(root: &Metadata) -> Self {
        Self {
            volume: volume_of(root),
        }
    }

    fn visit(&self, entry: &DirEntry, visit: &mut Visit<'_>) -> ControlFlow<()> {
        let name = entry.file_name();
        let name = name.as_encoded_bytes();
        // Não segue links: descreve o próprio item.
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(error) => {
                let name = Some(name);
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
        let size = Size {
            disk: disk_size(&metadata),
            logical: metadata.len(),
        };
        let leaf = Leaf {
            kind,
            size: if sized { size } else { Size::default() },
            modified: modified(&metadata),
            links: links(&metadata),
            attributes: Attributes::default(),
        };
        visit(Found::Leaf { name, leaf })
    }
}

impl DirReader for PortableReader {
    type Buffer = ();

    fn read(&self, dir: &Path, _: &mut (), visit: &mut Visit<'_>) -> io::Result<()> {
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

    const LISTS_EXACT_SIZES: bool = true;

    fn exact_size(&self, path: &Path) -> io::Result<Size> {
        let metadata = fs::symlink_metadata(path)?;
        Ok(Size {
            disk: disk_size(&metadata),
            logical: metadata.len(),
        })
    }

    fn estimates(&self) -> Estimates {
        Estimates {
            disk: !cfg!(unix),
            hard_links: !cfg!(unix),
        }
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

#[cfg(unix)]
fn links(metadata: &Metadata) -> Links {
    use std::os::unix::fs::MetadataExt;
    // A varredura não sai do volume, então o número do arquivo basta.
    let key = hectare_core::FileKey(metadata.ino().into());
    match metadata.nlink() {
        _ if metadata.is_dir() => Links::Unknown,
        0 | 1 => Links::Single(key),
        _ => Links::Shared(key),
    }
}

#[cfg(not(unix))]
fn links(_: &Metadata) -> Links {
    Links::Unknown
}
