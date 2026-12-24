//! Interpreta os bytes do NTFS.
//!
//! Este crate não acessa o disco e não confia nos dados: toda leitura confere
//! os limites, e um registro estragado vira um [`NtfsError`].
//!
//! O caminho de um arquivo pelo crate:
//!
//! 1. [`Boot::parse`] lê o primeiro setor do volume e diz onde a MFT começa.
//! 2. [`Record::parse`] confere um registro da MFT.
//! 3. [`FileParts::read`] tira dele o que o Hectare usa, e
//!    [`FileParts::join`] soma os registros de um mesmo arquivo.
//! 4. [`Record::names`] traz os nomes e as pastas em que o arquivo está.
//!
//! O formato está descrito em `features/scan/docs/formato-ntfs.md`.

#![forbid(unsafe_code)]

mod attribute;
mod boot;
mod bytes;
mod error;
mod fixup;
mod merge;
mod name;
mod record;
mod runs;

pub use attribute::{Attribute, Body, Extent, Kind, StreamSize};
pub use boot::Boot;
pub use error::NtfsError;
pub use merge::{FileFacts, FileParts};
pub use name::FileName;
pub use record::{FileRef, Record};
pub use runs::{Run, runs};
