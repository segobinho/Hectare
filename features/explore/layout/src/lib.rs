//! Posições, tamanhos e cores dos gráficos do Hectare.
//!
//! Este crate não conhece janela nem disco. Ele recebe uma
//! [`Tree`](hectare_core::Tree) e devolve uma lista pronta para pintar, em que
//! cada pasta vem antes do próprio conteúdo.
//!
//! [`treemap()`] e [`sunburst()`] calculam as posições. As cores são um passo à
//! parte, em [`tones`], para que trocar de cor não refaça o desenho.

#![forbid(unsafe_code)]

mod chart;
mod color;
mod geometry;
mod group;
mod hit;
mod kind;
mod sunburst;
mod treemap;

pub use chart::{Cell, Chart, Key, Measure};
pub use color::{Age, ColorBy, Palette, Rgb, Tone, tones};
pub use geometry::{Arc, Point, Rect};
pub use kind::FileKind;
pub use sunburst::{SunburstOptions, sunburst};
pub use treemap::{Tile, TreemapOptions, treemap};
