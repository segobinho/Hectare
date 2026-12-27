//! Lê pastas com `getdents64` e `statx`.

use crate::{
    Estimates,
    sys::{DirReader, Found, Leaf, LeafKind, Links, Size, Visit},
};
use hectare_core::{Attributes, FileKey, Timestamp};
use rustix::{
    fd::{AsFd, OwnedFd},
    fs::{AtFlags, CWD, FileType, Mode, OFlags, RawDir, Statx, StatxFlags, openat, statx},
    io::{Errno, retry_on_intr},
};
use std::{
    io,
    mem::MaybeUninit,
    ops::ControlFlow,
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::Path,
};

#[cfg(test)]
mod tests;

/// Espaço para parte da lista de uma pasta.
const BUFFER: usize = 64 << 10;

/// O Linux recusa caminhos a partir de 4.096 bytes, contando o zero final.
const LONGEST: usize = 4095;

/// Só o que a varredura usa. Pedir menos pode evitar trabalho em discos de
/// rede.
const FIELDS: StatxFlags = StatxFlags::TYPE
    .union(StatxFlags::NLINK)
    .union(StatxFlags::MTIME)
    .union(StatxFlags::INO)
    .union(StatxFlags::SIZE)
    .union(StatxFlags::BLOCKS);

/// Lê pastas sem sair do volume da raiz.
#[derive(Debug)]
pub(crate) struct NativeReader {
    volume: (u32, u32),
}

impl NativeReader {
    /// Prepara a leitura do volume em que `root` está. Devolve `None` se o
    /// sistema não tiver `statx`, que chegou no Linux 4.11.
    pub(crate) fn new(root: &Path) -> Option<Self> {
        let root = open_dir(root).ok()?;
        let found = statx(&root, c"", AtFlags::EMPTY_PATH, FIELDS).ok()?;
        Some(Self {
            volume: volume_of(&found),
        })
    }

    fn visit(
        &self,
        dir: &OwnedFd,
        name: &std::ffi::CStr,
        visit: &mut Visit<'_>,
    ) -> ControlFlow<()> {
        // Não segue links nem monta nada: descreve o próprio item.
        let flags = AtFlags::SYMLINK_NOFOLLOW | AtFlags::NO_AUTOMOUNT;
        let found = retry_on_intr(|| statx(dir, name, flags, FIELDS));
        let name = name.to_bytes();
        let found = match found {
            Ok(found) => found,
            Err(error) => {
                let (name, error) = (Some(name), error.into());
                return visit(Found::Problem { name, error });
            }
        };
        let (kind, sized) = match FileType::from_raw_mode(found.stx_mode.into()) {
            FileType::Directory if volume_of(&found) == self.volume => {
                return visit(Found::Dir { name });
            }
            FileType::Directory => (LeafKind::Link, false),
            FileType::Symlink => (LeafKind::Link, true),
            FileType::RegularFile => (LeafKind::File, true),
            _ => (LeafKind::Other, false),
        };
        let size = Size {
            // O sistema conta sempre em blocos de 512 bytes.
            disk: found.stx_blocks.saturating_mul(512),
            logical: found.stx_size,
        };
        // Em pastas, o número de nomes conta as subpastas.
        let key = FileKey(found.stx_ino.into());
        let links = if kind == LeafKind::Link && !sized {
            Links::Unknown
        } else if found.stx_nlink > 1 {
            Links::Shared(key)
        } else {
            Links::Single(key)
        };
        let leaf = Leaf {
            kind,
            size: if sized { size } else { Size::default() },
            modified: Timestamp::from_unix(found.stx_mtime.tv_sec),
            links,
            attributes: Attributes::default(),
        };
        visit(Found::Leaf { name, leaf })
    }
}

/// Memória que cada thread reaproveita.
pub(crate) struct ListBuffer(Box<[MaybeUninit<u8>]>);

impl Default for ListBuffer {
    fn default() -> Self {
        Self(Box::new_uninit_slice(BUFFER))
    }
}

impl DirReader for NativeReader {
    type Buffer = ListBuffer;

    fn read(&self, dir: &Path, buffer: &mut ListBuffer, visit: &mut Visit<'_>) -> io::Result<()> {
        let dir = open_dir(dir)?;
        let mut list = RawDir::new(&dir, &mut buffer.0);
        while let Some(entry) = list.next() {
            let next = match entry {
                Ok(entry) if matches!(entry.file_name().to_bytes(), b"." | b"..") => continue,
                Ok(entry) => self.visit(&dir, entry.file_name(), visit),
                Err(Errno::INTR) => continue,
                Err(error) => {
                    // Depois de um erro na lista, insistir repetiria o erro.
                    let error = error.into();
                    _ = visit(Found::Problem { name: None, error });
                    break;
                }
            };
            if next.is_break() {
                break;
            }
        }
        Ok(())
    }

    const LISTS_EXACT_SIZES: bool = true;

    fn exact_size(&self, path: &Path) -> io::Result<Size> {
        let metadata = std::fs::symlink_metadata(path)?;
        Ok(Size {
            disk: metadata.blocks().saturating_mul(512),
            logical: metadata.len(),
        })
    }

    fn estimates(&self) -> Estimates {
        Estimates::default()
    }
}

fn volume_of(found: &Statx) -> (u32, u32) {
    (found.stx_dev_major, found.stx_dev_minor)
}

/// Abre uma pasta para ler a lista. Um caminho longo demais é aberto em
/// trechos, cada um a partir do anterior.
fn open_dir(path: &Path) -> io::Result<OwnedFd> {
    let path = path.as_os_str().as_bytes();
    if path.len() <= LONGEST {
        return open(CWD, path, OFlags::RDONLY);
    }
    // O caminho é absoluto. Sem a barra, cada trecho parte da pasta anterior.
    let mut dir = open(CWD, b"/", OFlags::PATH)?;
    let mut rest = &path[1..];
    while rest.len() > LONGEST {
        let cut = rest[..LONGEST].iter().rposition(|&byte| byte == b'/');
        // Um nome tem no máximo 255 bytes, então sempre há uma barra.
        let cut = cut.ok_or(Errno::NAMETOOLONG)?;
        dir = open(&dir, &rest[..cut], OFlags::PATH)?;
        rest = &rest[cut + 1..];
    }
    open(&dir, rest, OFlags::RDONLY)
}

fn open(from: impl AsFd, path: &[u8], access: OFlags) -> io::Result<OwnedFd> {
    let flags = access | OFlags::DIRECTORY | OFlags::CLOEXEC;
    let opened = retry_on_intr(|| openat(&from, path, flags, Mode::empty()));
    opened.map_err(io::Error::from)
}
