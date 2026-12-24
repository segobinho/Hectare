//! Modelo de dados do Hectare.
//!
//! Este crate não conhece disco, sistema operacional nem interface. As outras
//! partes do projeto dependem dele, e ele não depende de nenhuma.
//!
//! Uma varredura entrega lotes a [`TreeBuilder`], que devolve uma [`Tree`]
//! pronta para consulta.

mod aggregate;
mod batch;
mod builder;
mod error;
mod ext;
mod hardlinks;
mod names;
mod node;
mod size;
mod sort;
mod store;
mod tree;

pub use batch::{Batch, FileKey, Item};
pub use builder::{DirIds, TreeBuilder};
pub use error::TreeError;
pub use ext::Extension;
pub use node::{DirId, EntryKind, NodeId, Timestamp};
pub use size::{ByteSize, HumanSize, Unit};
pub use sort::{Direction, SortKey};
pub use tree::{Completeness, Entry, MemoryUse, Tree};
