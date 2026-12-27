//! Discos que podem ser varridos.

use crate::sys;
use hectare_core::ByteSize;
use std::{
    ffi::OsString,
    io,
    path::{Path, PathBuf},
};

#[cfg(test)]
mod tests;

/// Um volume montado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Volume {
    /// Pasta em que o volume começa, como `C:\` ou `/home`.
    pub root: PathBuf,
    /// Nome dado por quem usa, se houver.
    pub label: Option<OsString>,
    /// Sistema de arquivos, como `NTFS` ou `ext4`.
    pub file_system: String,
    /// Número que o sistema deu ao volume quando ele foi formatado. Outro disco
    /// com a mesma letra tem outro número.
    pub id: Option<u64>,
    /// Tamanho do volume.
    pub total: ByteSize,
    /// Espaço que ainda pode ser usado.
    pub free: ByteSize,
    /// Tipo do disco.
    pub media: Media,
}

/// Tipo de um disco.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Media {
    /// Sem partes móveis.
    Ssd,
    /// Disco rígido, com uma cabeça que se move.
    Hdd,
    /// Pasta de outro computador.
    Network,
    /// O sistema não informou.
    Unknown,
}

/// Lista os volumes montados, na ordem do sistema.
///
/// Os que não respondem ficam de fora. Um disco de rede desligado pode
/// atrasar a resposta.
///
/// # Errors
///
/// Falha se o sistema não informar a lista. Ainda não há suporte para macOS.
pub fn volumes() -> io::Result<Vec<Volume>> {
    #[cfg(windows)]
    return sys::windows::volume::volumes();
    #[cfg(target_os = "linux")]
    return sys::linux::volume::volumes();
    #[cfg(not(any(windows, target_os = "linux")))]
    return Err(io::ErrorKind::Unsupported.into());
}

/// O volume em que `path`, um caminho completo, está. `None` se o sistema não
/// informar.
#[must_use]
pub fn volume_of(path: &Path) -> Option<Volume> {
    #[cfg(windows)]
    return sys::windows::volume::volume_of(path);
    #[cfg(target_os = "linux")]
    return sys::linux::volume::volume_of(path);
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = path;
        None
    }
}
