//! Telas de busca e análise: buscar, maiores arquivos, tipos e idade.
//!
//! O [`Analyzer`] reúne as quatro e calcula só a que está à vista. As contas
//! são do crate `hectare-analyze`.

mod actions;
mod analyzer;
mod export;
mod filters;
mod largest;
mod list;
mod search;
mod summary;
mod work;

rust_i18n::i18n!("locales", fallback = "en");

pub use actions::bind_keys;
pub use analyzer::{AnalyzeTab, Analyzer, ShowInExplorer};
