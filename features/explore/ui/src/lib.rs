//! Tela de exploração: a tabela em árvore, o caminho e o item selecionado.

mod actions;
mod breadcrumb;
mod columns;
mod rows;
mod selection_bar;
mod table;

rust_i18n::i18n!("locales", fallback = "en");

pub use actions::bind_keys;
pub use breadcrumb::breadcrumb;
pub use selection_bar::selection_bar;
pub use table::FileTable;
