//! Peças comuns das telas, já com as cores e as medidas do tema.

mod button;
mod cells;
mod chip;
mod empty;
mod footer;
mod meter;
mod navigation;
mod notice;
mod option_row;
mod path_text;
mod question;
mod sample;
mod segmented;

pub use button::{BarButton, bar_button, bar_icon_button, button, danger_button, primary_button};
pub use cells::cell_paddings;
pub use chip::chip;
pub use empty::empty_state;
pub use footer::{footer, footer_text};
pub use meter::meter;
pub use navigation::{TabState, side_item, tab};
pub use notice::{Tone, notice_band, notice_block};
pub use option_row::option_row;
pub use path_text::path_text;
pub use question::question_dialog;
pub use sample::sample;
pub use segmented::segmented;
