//! Cores, letras, componentes e textos comuns das telas do Hectare.
//!
//! As telas pedem tudo pelo nome da função, com [`ActiveDesign::design`]. O
//! guia visual está no `README.md` desta pasta.

mod assets;
mod color;
mod colors;
pub mod components;
mod design;
mod format;
mod library;
mod theme;
mod watch;

pub use assets::{Assets, LOGO, load_fonts};
pub use color::{Color, InvalidColor};
pub use colors::{ChartColors, Colors, STEPS, Swatch};
pub use design::{ActiveDesign, Corner, Design, Look, Part, Space, TextSize, Zoom, window_size};
pub use format::Language;
pub use library::{DEFAULT_THEME, Failure, Library, LibraryTheme};
pub use theme::{KINDS, Mode, Palette, Theme, ThemeError, ThemeProblem};
pub use watch::watch_themes;
