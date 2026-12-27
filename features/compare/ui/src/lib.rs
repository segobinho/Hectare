//! Telas da comparação entre duas datas e das leituras salvas.
//!
//! O [`Shelf`] cuida dos arquivos, e o [`Comparer`] das contas. Quem lê o disco é
//! outra fatia: a janela entrega o que falta em [`Links`] e atende os pedidos.

mod actions;
mod ask;
mod changes;
mod comparer;
mod list;
mod notice;
mod saved;
mod shelf;

rust_i18n::i18n!("locales", fallback = "en");

pub use actions::{CompareWithNow, ReadNow, bind_keys};
pub use changes::View;
pub use comparer::{Comparer, ComparerEvent, view_controls};
pub use notice::dated_notice;
pub use saved::SavedPage;
pub use shelf::{Links, Shelf, ShelfEvent};
