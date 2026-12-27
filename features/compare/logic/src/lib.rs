//! Leituras salvas do Hectare.
//!
//! Este crate não conhece janela. [`write`](write()) guarda uma árvore em um
//! arquivo, [`read`](read()) a devolve sem ler o disco, e [`Comparison`] diz o
//! que mudou entre duas. [`Library`] cuida da pasta em que os arquivos ficam.
//!
//! O formato está descrito em `features/compare/docs/formato.md`.

#![forbid(unsafe_code)]

mod diff;
mod export;
mod format;
mod library;
mod read;
mod write;

pub use diff::{Case, Change, Comparison, Count, Pair, Row};
pub use export::{Export, Table};
pub use format::{Details, Info, VolumeInfo};
pub use library::{EXTENSION, Library, Saved, replace, save};
pub use read::{ReadError, read, read_info};
pub use write::write;
