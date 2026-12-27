//! Tela de exploração: a tabela em árvore, o gráfico, o caminho e o item
//! selecionado.

mod actions;
mod breadcrumb;
mod charts;
mod columns;
mod disk_strip;
mod explorer;
mod menu;
mod rows;
mod selection_bar;
mod table;

rust_i18n::i18n!("locales", fallback = "en");

pub use actions::{ReadFolder, SearchFolder, bind_keys};
pub use breadcrumb::breadcrumb;
pub use charts::{ChartKind, Coloring};
pub use explorer::{ExplorePreferences, Explorer, PreferencesChanged, chart_controls};
pub use selection_bar::selection_bar;
