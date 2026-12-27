//! O gráfico na janela, usado por mais de uma fatia.
//!
//! As posições vêm do `hectare-viz`. Aqui elas são pintadas e ligadas ao mouse,
//! ao teclado e à [`Session`](hectare_session::Session).

mod actions;
mod chart;

rust_i18n::i18n!("locales", fallback = "en");

pub use actions::bind_keys;
pub use chart::{ChartKind, Charts, Coloring, Differences, ItemMenu};
