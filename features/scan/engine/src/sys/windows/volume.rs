//! Volumes e tipo de disco no Windows.

use super::calls;
use crate::volume::{Media, Volume};
use hectare_core::ByteSize;
use std::{
    ffi::OsStr,
    fs::OpenOptions,
    io,
    os::windows::fs::OpenOptionsExt,
    path::{Component, Path, Prefix},
};
use windows_sys::Win32::{
    Storage::FileSystem::SYNCHRONIZE, System::WindowsProgramming::DRIVE_REMOTE,
};

/// Volumes que têm uma letra e podem ser lidos agora. Um leitor de cartão
/// vazio fica de fora.
pub(crate) fn volumes() -> io::Result<Vec<Volume>> {
    let letters = calls::drives()?;
    let used = ('A'..='Z')
        .enumerate()
        .filter(|(bit, _)| letters >> bit & 1 != 0);
    let roots = used.map(|(_, letter)| format!("{letter}:\\"));
    Ok(roots.filter_map(|root| describe(&root).ok()).collect())
}

/// O volume da letra com que `path` começa.
pub(crate) fn volume_of(path: &Path) -> Option<Volume> {
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return None;
    };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
        return None;
    };
    describe(&format!("{}:\\", char::from(letter))).ok()
}

fn describe(root: &str) -> io::Result<Volume> {
    let name = OsStr::new(root);
    let (label, system, id) = calls::volume_names(name)?;
    let (total, free) = calls::space(name)?;
    Ok(Volume {
        root: root.into(),
        label: (!label.is_empty()).then_some(label),
        file_system: system.to_string_lossy().into_owned(),
        id: (id != 0).then_some(id.into()),
        total: ByteSize::new(total),
        free: ByteSize::new(free),
        media: media(root),
    })
}

/// Tipo do disco que começa em `root`, como `C:\`.
pub(crate) fn media(root: &str) -> Media {
    if calls::drive_type(OsStr::new(root)) == DRIVE_REMOTE {
        return Media::Network;
    }
    // `C:\` vira `\\.\C:`, que é o disco, e não a pasta.
    let letter = root.trim_end_matches('\\');
    // Sem pedir leitura, abrir o disco não exige ser administrador.
    let volume = OpenOptions::new()
        .access_mode(SYNCHRONIZE)
        .open(format!(r"\\.\{letter}"));
    match volume.and_then(|volume| calls::has_seek_penalty(&volume)) {
        Ok(true) => Media::Hdd,
        Ok(false) => Media::Ssd,
        Err(_) => Media::Unknown,
    }
}
