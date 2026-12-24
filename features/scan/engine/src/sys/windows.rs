//! Leitura de NTFS e ReFS com as chamadas do Windows.

mod calls;
pub(crate) mod dir;
mod entry;
pub(crate) mod raw_volume;
pub(crate) mod volume;
