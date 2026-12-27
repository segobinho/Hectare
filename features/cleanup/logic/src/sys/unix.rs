use super::{Child, Facts, Hold, Identity, Kind};
use hectare_core::Timestamp;
use rustix::{
    fd::OwnedFd,
    fs::{AtFlags, CWD, Dir, FileType, Mode, OFlags, Stat, openat, statat, unlinkat},
    io::Errno,
};
use std::{
    ffi::{OsStr, OsString},
    io,
    os::unix::ffi::OsStringExt as _,
    path::Path,
};

/// Pasta aberta. O que se apaga é sempre relativo a ela, então trocar o
/// caminho por um link não muda o destino.
#[derive(Debug)]
pub(crate) struct Folder {
    folder: OwnedFd,
    device: u64,
}

impl Folder {
    pub(crate) fn open(path: &Path, _: Hold) -> io::Result<Self> {
        Self::new(openat(CWD, path, FLAGS, Mode::empty())?)
    }

    pub(crate) fn open_child(&self, name: &OsStr, _: Hold) -> io::Result<Self> {
        Self::new(openat(&self.folder, name, FLAGS, Mode::empty())?)
    }

    fn new(folder: OwnedFd) -> io::Result<Self> {
        let device = rustix::fs::fstat(&folder)?.st_dev;
        Ok(Self { folder, device })
    }

    /// O conteúdo, lido aos poucos.
    pub(crate) fn children(&self) -> io::Result<Children> {
        Ok(Children {
            folder: Dir::read_from(&self.folder)?,
            device: self.device,
        })
    }

    /// Identidade de um item da pasta e quantos nomes ele tem.
    pub(crate) fn identify(&self, name: &OsStr) -> io::Result<(Identity, u64)> {
        let stat = statat(&self.folder, name, AtFlags::SYMLINK_NOFOLLOW)?;
        let identity = Identity {
            volume: stat.st_dev,
            index: stat.st_ino,
            facts: facts(&stat, self.device),
            seconds: Timestamp::from_unix(stat.st_mtime),
        };
        // O tipo do campo muda com o processador.
        #[allow(clippy::useless_conversion, reason = "é outro tipo no ARM")]
        Ok((identity, stat.st_nlink.into()))
    }

    /// Apaga um item. Um link sai sem levar o destino. Uma pasta só sai vazia.
    pub(crate) fn remove(&self, name: &OsStr, kind: Kind) -> io::Result<()> {
        let flags = match kind {
            Kind::File | Kind::Link | Kind::DirLink => AtFlags::empty(),
            Kind::Dir => AtFlags::REMOVEDIR,
            Kind::Mount => return Err(io::ErrorKind::PermissionDenied.into()),
        };
        Ok(unlinkat(&self.folder, name, flags)?)
    }
}

/// Itens de uma pasta.
#[derive(Debug)]
pub(crate) struct Children {
    folder: Dir,
    device: u64,
}

impl Iterator for Children {
    type Item = io::Result<Child>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let child = match self.folder.read()? {
                Ok(child) => child,
                Err(error) => return Some(Err(error.into())),
            };
            let name = OsString::from_vec(child.file_name().to_bytes().to_vec());
            if name == "." || name == ".." {
                continue;
            }
            let folder = match self.folder.fd() {
                Ok(folder) => folder,
                Err(error) => return Some(Err(error.into())),
            };
            return match statat(folder, &name, AtFlags::SYMLINK_NOFOLLOW) {
                Ok(stat) => Some(Ok(Child {
                    facts: facts(&stat, self.device),
                    name,
                })),
                // Saiu no meio da leitura.
                Err(Errno::NOENT) => continue,
                Err(error) => Some(Err(error.into())),
            };
        }
    }
}

fn facts(stat: &Stat, device: u64) -> Facts {
    let kind = match FileType::from_raw_mode(stat.st_mode) {
        FileType::Directory if stat.st_dev != device => Kind::Mount,
        FileType::Directory => Kind::Dir,
        FileType::Symlink => Kind::Link,
        _ => Kind::File,
    };
    let size = if kind == Kind::File { stat.st_size } else { 0 };
    Facts {
        kind,
        size: u64::try_from(size).unwrap_or_default(),
        modified: i128::from(stat.st_mtime) * 1_000_000_000 + i128::from(stat.st_mtime_nsec),
        is_cloud: false,
        is_system: false,
    }
}

/// Aqui qualquer nome é só um nome.
pub(crate) fn is_plain_name(name: &OsStr) -> bool {
    !name.is_empty() && name != "." && name != ".."
}

const FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

/// No Unix, um disco montado não é um link.
pub(crate) fn is_volume_link(_: &Path) -> bool {
    false
}
