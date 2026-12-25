//! Leitura de NTFS e ReFS com as chamadas do Windows.

mod calls;
pub(crate) mod dir;
pub(crate) mod elevate;
mod entry;
pub(crate) mod pipe;
pub(crate) mod process;
pub(crate) mod raw_volume;
pub(crate) mod volume;
