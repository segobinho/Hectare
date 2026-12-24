//! Modelo de dados do Hectare.
//!
//! Este crate não conhece disco, sistema operacional nem interface. As outras
//! partes do projeto dependem dele, e ele não depende de nenhuma.

mod size;

pub use size::{ByteSize, HumanSize, Unit};
