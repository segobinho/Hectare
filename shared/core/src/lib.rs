//! Modelo de dados do Hectare.
//!
//! Este crate não conhece disco, sistema operacional nem interface. As outras
//! partes do projeto dependem dele, e ele não depende de nenhuma.
//!
//! Uma varredura entrega lotes a [`TreeBuilder`], que devolve uma [`Tree`]
//! pronta para consulta.

#![forbid(unsafe_code)]

mod age;
mod aggregate;
mod batch;
mod builder;
mod csv;
mod error;
mod ext;
mod hardlinks;
mod identity;
mod kind;
mod names;
mod node;
mod outline;
mod pages;
mod patch;
mod path;
mod preview;
mod removal;
mod size;
mod sort;
mod store;
mod tree;

pub use age::Age;
pub use batch::{Batch, FileKey, Item};
pub use builder::{DirIds, SharedFile, TreeBuilder};
pub use csv::write_csv_cell;
pub use error::TreeError;
pub use ext::{ExtId, Extension};
pub use kind::FileKind;
pub use node::{Attributes, DirId, EntryKind, NodeId, Timestamp};
pub use patch::Patch;
pub use path::ItemPath;
pub use preview::{Outline, Preview, PreviewFolder, PreviewItem};
pub use size::{ByteSize, HumanSize, Unit};
pub use sort::{Direction, SortKey, compare_names};
pub use tree::{Completeness, Entry, MemoryUse, Tree};
