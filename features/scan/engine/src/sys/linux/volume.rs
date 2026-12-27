//! Volumes e tipo de disco no Linux.

use crate::volume::{Media, Volume};
use hectare_core::ByteSize;
use std::{
    ffi::OsString,
    fs, io,
    os::{
        linux::fs::MetadataExt,
        unix::{ffi::OsStringExt, fs::FileTypeExt},
    },
    path::{Path, PathBuf},
};

#[cfg(test)]
mod tests;

/// Sistemas de arquivos que não guardam dados em um disco.
const IN_MEMORY: [&str; 5] = ["tmpfs", "devtmpfs", "ramfs", "squashfs", "efivarfs"];
const NETWORK: [&str; 6] = ["nfs", "nfs4", "cifs", "smb3", "ceph", "fuse.sshfs"];

/// Uma linha de `/proc/self/mountinfo`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Mount {
    /// Número do volume, como `8:1`.
    device: String,
    root: PathBuf,
    file_system: String,
    source: PathBuf,
}

/// Volumes montados que guardam dados. O mesmo disco montado em dois lugares
/// aparece uma vez, no caminho mais curto.
pub(crate) fn volumes() -> io::Result<Vec<Volume>> {
    let mounts = parse(&fs::read("/proc/self/mountinfo")?);
    Ok(choose(mounts).iter().filter_map(describe).collect())
}

/// O volume montado mais perto de `path`.
pub(crate) fn volume_of(path: &Path) -> Option<Volume> {
    let mounts = parse(&fs::read("/proc/self/mountinfo").ok()?);
    let around = mounts.iter().filter(|mount| path.starts_with(&mount.root));
    // Entre dois no mesmo lugar, vale o que foi montado por último.
    describe(around.max_by_key(|mount| mount.root.as_os_str().len())?)
}

fn parse(list: &[u8]) -> Vec<Mount> {
    let lines = list.split(|&byte| byte == b'\n');
    lines.filter_map(parse_line).collect()
}

fn parse_line(line: &[u8]) -> Option<Mount> {
    let mut fields = line.split(|&byte| byte == b' ');
    let device = fields.nth(2)?;
    let root = fields.nth(1)?;
    // Depois dos campos opcionais, cuja quantidade varia, há um hífen.
    fields.find(|&field| field == b"-")?;
    let text = |field: &[u8]| String::from_utf8_lossy(field).into_owned();
    Some(Mount {
        device: text(device),
        root: unescape(root),
        file_system: text(fields.next()?),
        source: unescape(fields.next()?),
    })
}

/// Espaços e outros separadores vêm como `\040`, em base oito.
fn unescape(field: &[u8]) -> PathBuf {
    let mut path = Vec::with_capacity(field.len());
    let mut rest = field;
    while let [byte, tail @ ..] = rest {
        rest = tail;
        if let (b'\\', [a @ b'0'..=b'3', b @ b'0'..=b'7', c @ b'0'..=b'7', tail @ ..]) =
            (byte, tail)
        {
            path.push((a - b'0') << 6 | (b - b'0') << 3 | (c - b'0'));
            rest = tail;
        } else {
            path.push(*byte);
        }
    }
    OsString::from_vec(path).into()
}

fn choose(mounts: Vec<Mount>) -> Vec<Mount> {
    let mut chosen: Vec<Mount> = Vec::new();
    for mount in mounts {
        let kind = mount.file_system.as_str();
        // Em um contêiner, a raiz costuma ser `overlay`.
        let is_layer = kind == "overlay" && mount.root != Path::new("/");
        if IN_MEMORY.contains(&kind) || is_layer {
            continue;
        }
        let same = |other: &&mut Mount| {
            other.device == mount.device
                || (mount.source.is_absolute() && other.source == mount.source)
        };
        match chosen.iter_mut().find(same) {
            Some(other) if other.root.as_os_str().len() > mount.root.as_os_str().len() => {
                *other = mount;
            }
            Some(_) => {}
            None => chosen.push(mount),
        }
    }
    chosen
}

/// `None` se o volume não responder ou não tiver tamanho, como o `/proc`.
fn describe(mount: &Mount) -> Option<Volume> {
    let space = rustix::fs::statvfs(&mount.root).ok()?;
    let size = |blocks: u64| ByteSize::new(blocks.saturating_mul(space.f_frsize));
    (space.f_blocks > 0).then(|| Volume {
        root: mount.root.clone(),
        label: None,
        file_system: mount.file_system.clone(),
        id: (space.f_fsid != 0).then_some(space.f_fsid),
        total: size(space.f_blocks),
        free: size(space.f_bavail),
        media: media_of(mount),
    })
}

fn media_of(mount: &Mount) -> Media {
    if NETWORK.contains(&mount.file_system.as_str()) {
        return Media::Network;
    }
    // O btrfs usa um número próprio, que não é o do disco.
    let device = match fs::metadata(&mount.source) {
        Ok(found) if found.file_type().is_block_device() => {
            let number = found.st_rdev();
            let (major, minor) = (rustix::fs::major(number), rustix::fs::minor(number));
            format!("{major}:{minor}")
        }
        _ => mount.device.clone(),
    };
    // Uma partição não tem esta informação, mas o disco acima dela tem.
    let base = Path::new("/sys/dev/block").join(device);
    let places = ["queue/rotational", "../queue/rotational"];
    let found = places
        .iter()
        .find_map(|place| fs::read(base.join(place)).ok());
    match found.as_deref() {
        Some(b"1\n") => Media::Hdd,
        Some(b"0\n") => Media::Ssd,
        _ => Media::Unknown,
    }
}
