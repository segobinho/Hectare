//! Telas da leitura: início, andamento, avisos, erros e opções.
//!
//! O [`Reader`] cuida da leitura. As telas só o mostram e repassam os pedidos.

mod badge;
mod disks;
mod home;
mod issues;
mod notices;
mod options;
mod preferences;
mod progress;
mod reader;

rust_i18n::i18n!("locales", fallback = "en");

pub use badge::following_badge;
pub use disks::place_name;
pub use home::Home;
pub use issues::IssuesPage;
pub use notices::reading_notice;
pub use options::reading_options;
pub use preferences::{ReadingPreferences, Recent};
pub use progress::{progress_band, reading_hint};
pub use reader::{Following, Reader, ReaderEvent};
