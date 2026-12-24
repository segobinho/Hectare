//! Lê um volume direto do disco, sem passar pelos arquivos.

use super::{calls, dir::open_dir};
use crate::mft::Source;
use hectare_ntfs::FileRef;
use std::{
    fs::{File, OpenOptions},
    io,
    os::windows::fs::OpenOptionsExt,
    path::Path,
};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_NO_BUFFERING, FILE_FLAG_OVERLAPPED};

/// Um volume NTFS aberto só para leitura.
#[derive(Debug)]
pub(crate) struct RawVolume {
    file: File,
    dir: FileRef,
}

impl RawVolume {
    /// Abre o volume em que `path` está. Devolve `None` se ele não for NTFS.
    ///
    /// Falha se quem pede não for administrador.
    pub(crate) fn open(drive: char, path: &Path) -> io::Result<Option<Self>> {
        let dir = open_dir(path)?;
        if calls::file_system_of(&dir)? != "NTFS" {
            return Ok(None);
        }
        // No NTFS, o número tem 64 bits, e o resto é zero.
        let dir = FileRef::from_raw(calls::file_id(&dir)? as u64);
        // Sem o cache, a leitura não toma a memória dos outros programas. A
        // outra opção deixa as threads lerem ao mesmo tempo.
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_NO_BUFFERING | FILE_FLAG_OVERLAPPED)
            .open(format!(r"\\.\{drive}:"))?;
        Ok(Some(Self { file, dir }))
    }

    /// Registro da pasta usada para abrir o volume.
    pub(crate) const fn dir(&self) -> FileRef {
        self.dir
    }
}

impl Source for RawVolume {
    fn read_at(&self, mut offset: u64, mut buffer: &mut [u8]) -> io::Result<()> {
        while !buffer.is_empty() {
            let read = calls::read_at(&self.file, offset, buffer)?;
            if read == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            offset += read as u64;
            buffer = &mut buffer[read..];
        }
        Ok(())
    }
}
