//! Tela de limpeza: a lista do que será apagado, a confirmação, o andamento e o
//! resultado.
//!
//! O [`Cleaner`] é o único lugar do programa que chama o `hectare-ops`.

mod actions;
mod buttons;
mod check;
mod cleaner;
mod confirm;
mod page;
mod report;
mod rows;
mod table;

rust_i18n::i18n!("locales", fallback = "en");

pub use actions::bind_keys;
pub use buttons::cleanup_buttons;
pub use cleaner::{Cleaner, CleanerEvent};
