//! O que está aberto no Hectare: a árvore, a pasta atual e a seleção.
//!
//! As fatias não se conhecem. Cada uma lê e altera a [`Session`], e as outras
//! acompanham.

mod session;

pub use session::{Content, Place, Reading, Session, Sort};
