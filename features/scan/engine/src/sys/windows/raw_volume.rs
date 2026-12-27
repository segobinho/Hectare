//! Lê um volume direto do disco, sem passar pelos arquivos.

use super::{calls, dir::open_dir};
use crate::mft::Source;
use std::{
    fs::{File, OpenOptions},
    io,
    os::windows::fs::OpenOptionsExt,
    path::Path,
};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_NO_BUFFERING, FILE_FLAG_OVERLAPPED};

/// Registro de uma pasta na tabela do volume dela. Devolve `None` se ele não
/// for NTFS.
pub(crate) fn ntfs_dir(path: &Path) -> io::Result<Option<u64>> {
    let dir = open_dir(path)?;
    if calls::file_system_of(&dir)? != "NTFS" {
        return Ok(None);
    }
    // No NTFS, o número tem 64 bits, e o resto é zero.
    Ok(Some(calls::file_id(&dir)?.1 as u64))
}

/// Um volume aberto só para leitura.
#[derive(Debug)]
pub(crate) struct RawVolume {
    file: File,
}

impl RawVolume {
    /// Falha se quem pede não for administrador.
    pub(crate) fn open(drive: char) -> io::Result<Self> {
        // Sem o cache, a leitura não toma a memória dos outros programas. A
        // outra opção deixa as threads lerem ao mesmo tempo.
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_NO_BUFFERING | FILE_FLAG_OVERLAPPED)
            .open(format!(r"\\.\{drive}:"))?;
        Ok(Self { file })
    }
}

impl Source for RawVolume {
    fn read_at(&self, mut offset: u64, mut buffer: &mut [u8]) -> io::Result<()> {
        while !buffer.is_empty() {
            let read = calls::read_at(&self.file, offset, buffer, &mut || true)?;
            if read == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            offset += read as u64;
            buffer = &mut buffer[read..];
        }
        Ok(())
    }
}
