use super::{Child, Facts, Hold, Identity, Kind};
use hectare_core::Timestamp;
use std::{
    ffi::OsStr,
    fs::{self, File, Metadata, OpenOptions, ReadDir},
    io,
    os::windows::fs::{FileTypeExt as _, MetadataExt as _, OpenOptionsExt as _},
    path::{Path, PathBuf},
};
use winapi_util::file::information;

// Nomes e valores da documentação do Windows.
const FILE_LIST_DIRECTORY: u32 = 0x1;
const FILE_READ_ATTRIBUTES: u32 = 0x80;
const FILE_SHARE_READ: u32 = 0x1;
const FILE_SHARE_WRITE: u32 = 0x2;
const FILE_SHARE_DELETE: u32 = 0x4;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x0004_0000;
const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;

/// Intervalos de 100 ns em um segundo.
const TICKS: u64 = 10_000_000;
/// Segundos de 1601, o início do Windows, até 1970.
const EPOCH: i64 = 11_644_473_600;

/// Pasta aberta. O Windows recusa trocar de lugar uma pasta aberta sem
/// `FILE_SHARE_DELETE`, e também as que estão acima dela.
#[derive(Debug)]
pub(crate) struct Folder {
    path: PathBuf,
    _lock: File,
}

impl Folder {
    pub(crate) fn open(path: &Path, hold: Hold) -> io::Result<Self> {
        let share = match hold {
            Hold::Free => FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            Hold::Still => FILE_SHARE_READ | FILE_SHARE_WRITE,
            Hold::Whole => FILE_SHARE_READ,
        };
        let lock = open(path, FILE_READ_ATTRIBUTES | FILE_LIST_DIRECTORY, share)?;
        // `is_dir` é falso em links, mesmo quando levam a uma pasta.
        if !lock.metadata()?.is_dir() {
            return Err(io::ErrorKind::NotADirectory.into());
        }
        Ok(Self {
            path: path.to_owned(),
            _lock: lock,
        })
    }

    pub(crate) fn open_child(&self, name: &OsStr, hold: Hold) -> io::Result<Self> {
        Self::open(&self.at(name)?, hold)
    }

    /// O conteúdo, lido aos poucos. Apagar itens no meio não atrapalha.
    pub(crate) fn children(&self) -> io::Result<Children> {
        fs::read_dir(&self.path).map(Children)
    }

    /// Identidade de um item da pasta e quantos nomes ele tem.
    pub(crate) fn identify(&self, name: &OsStr) -> io::Result<(Identity, u64)> {
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
        let file = open(&self.at(name)?, FILE_READ_ATTRIBUTES, share)?;
        let about = information(&file)?;
        let metadata = file.metadata()?;
        let identity = Identity {
            volume: about.volume_serial_number(),
            index: about.file_index(),
            facts: facts(&metadata),
            seconds: seconds(metadata.last_write_time()),
        };
        Ok((identity, about.number_of_links()))
    }

    /// Apaga um item. Um link sai sem levar o destino. Uma pasta só sai vazia.
    pub(crate) fn remove(&self, name: &OsStr, kind: Kind) -> io::Result<()> {
        let path = self.at(name)?;
        match kind {
            Kind::DirLink if is_volume_link(&path) => Err(io::ErrorKind::PermissionDenied.into()),
            Kind::File | Kind::Link => fs::remove_file(path),
            Kind::Dir | Kind::DirLink => fs::remove_dir(path),
            Kind::Mount => Err(io::ErrorKind::PermissionDenied.into()),
        }
    }

    fn at(&self, name: &OsStr) -> io::Result<PathBuf> {
        if is_plain_name(name) {
            Ok(self.path.join(name))
        } else {
            Err(io::ErrorKind::InvalidFilename.into())
        }
    }
}

/// Indica se o nome leva só a um item da pasta. Outros sistemas gravam em NTFS
/// nomes que o Windows leria como outra coisa: `a:b` é um pedaço de `a`.
pub(crate) fn is_plain_name(name: &OsStr) -> bool {
    let name = name.as_encoded_bytes();
    let is_special = |byte: &u8| matches!(byte, b':' | b'/' | b'\\' | 0);
    !name.is_empty() && name != b"." && name != b".." && !name.iter().any(is_special)
}

/// Itens de uma pasta.
#[derive(Debug)]
pub(crate) struct Children(ReadDir);

impl Iterator for Children {
    type Item = io::Result<Child>;

    fn next(&mut self) -> Option<Self::Item> {
        let child = self.0.next()?;
        Some(child.and_then(|child| {
            Ok(Child {
                facts: facts(&child.metadata()?),
                name: child.file_name(),
            })
        }))
    }
}

fn open(path: &Path, access: u32, share: u32) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(access)
        .share_mode(share)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

fn facts(metadata: &Metadata) -> Facts {
    let kind = metadata.file_type();
    let attributes = metadata.file_attributes();
    let has = |mask| attributes & mask != 0;
    let kind = if kind.is_symlink_dir() {
        Kind::DirLink
    } else if kind.is_symlink_file() {
        Kind::Link
    } else if kind.is_dir() {
        Kind::Dir
    } else {
        Kind::File
    };
    Facts {
        kind,
        size: if kind == Kind::File {
            metadata.len()
        } else {
            0
        },
        modified: i128::from(metadata.last_write_time()),
        is_cloud: has(FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS),
        is_system: has(FILE_ATTRIBUTE_SYSTEM),
    }
}

fn seconds(ticks: u64) -> Option<Timestamp> {
    let seconds = i64::try_from(ticks / TICKS).ok()? - EPOCH;
    Timestamp::from_unix(seconds)
}

/// Indica se o link é o ponto onde outro disco foi montado. Apagá-lo
/// desmontaria o disco.
pub(crate) fn is_volume_link(path: &Path) -> bool {
    // Sem saber o destino, é mais seguro tratar como se fosse.
    fs::read_link(path).map_or(true, |target| is_volume(&target))
}

fn is_volume(target: &Path) -> bool {
    let target = target.to_string_lossy().to_uppercase();
    let is_root = |rest: &str| rest.trim_end_matches('\\').len() <= 2;
    target.contains("VOLUME{") || is_root(target.trim_start_matches(r"\\?\"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_whole_disk_is_a_volume() {
        for disk in [r"D:\", "D:", r"\\?\D:\", r"\\?\Volume{1b3b1146}\"] {
            assert!(is_volume(Path::new(disk)), "{disk}");
        }
        for folder in [r"D:\a", r"\\?\D:\a", r"..\a"] {
            assert!(!is_volume(Path::new(folder)), "{folder}");
        }
    }
}
