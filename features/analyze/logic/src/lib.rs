//! Busca e análises do Hectare.
//!
//! Este crate não conhece janela. Ele recebe uma [`Tree`](hectare_core::Tree)
//! pronta e nunca a altera. [`Filter`] diz o que procurar, e serve igual à
//! janela e ao terminal.
//!
//! [`search`](search()) e [`largest`] devolvem [`Found`], [`summarize`] soma tipos e
//! idades, e [`Export`] grava os resultados.

#![forbid(unsafe_code)]

mod export;
mod filter;
mod fold;
mod parallel;
mod search;
mod summary;

pub use export::{Export, Table};
pub use filter::{AgeFilter, Filter};
pub use parallel::Cancel;
pub use search::{Found, Hit, largest, search};
pub use summary::{Share, Summary, summarize};
