//! Cores só destas imagens. As do programa vêm do tema.

use hectare_core::{Age, FileKind};
use hectare_viz::Tone;

/// Uma cor em sRGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgb(pub u8, pub u8, pub u8);

/// Cor de cada significado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Palette {
    /// Tipos de arquivo, na ordem de [`FileKind::ALL`].
    pub kinds: [Rgb; FileKind::ALL.len()],
    /// Idades, na ordem de [`Age::ALL`].
    pub ages: [Rgb; Age::ALL.len()],
    /// Níveis, a partir da pasta escolhida. Os mais fundos usam a última cor.
    pub depths: [Rgb; 7],
    /// Itens sem data.
    pub undated: Rgb,
    /// Soma de itens pequenos.
    pub smaller: Rgb,
}

impl Palette {
    /// Cores para fundo escuro.
    pub const DARK: Self = Self {
        kinds: [
            Rgb(0x23, 0x65, 0xD1),
            Rgb(0x43, 0xD5, 0xDC),
            Rgb(0xC4, 0x7D, 0xF4),
            Rgb(0xC3, 0xE1, 0x43),
            Rgb(0xF1, 0xAA, 0x92),
            Rgb(0xBB, 0x2C, 0x54),
            Rgb(0x52, 0xB2, 0x3B),
            Rgb(0x8A, 0x8A, 0x8A),
        ],
        ages: [
            Rgb(0x0F, 0x4A, 0x96),
            Rgb(0x1B, 0x64, 0xBE),
            Rgb(0x25, 0x7D, 0xE0),
            Rgb(0x6A, 0xAB, 0xF1),
            Rgb(0xB6, 0xD5, 0xF8),
        ],
        depths: [
            Rgb(0x0E, 0x3D, 0x7E),
            Rgb(0x17, 0x57, 0xAC),
            Rgb(0x23, 0x70, 0xCD),
            Rgb(0x33, 0x8C, 0xED),
            Rgb(0x6A, 0xAB, 0xF1),
            Rgb(0x9D, 0xC8, 0xF7),
            Rgb(0xCC, 0xE3, 0xFD),
        ],
        undated: Rgb(0x8A, 0x8A, 0x8A),
        smaller: Rgb(0x5A, 0x5A, 0x5A),
    };

    /// Cor de um significado.
    pub fn color(&self, tone: Tone) -> Rgb {
        match tone {
            Tone::Kind(kind) => self.kinds[kind as usize],
            Tone::Age(age) => self.ages[age as usize],
            Tone::Undated => self.undated,
            Tone::Depth(depth) => self.depths[usize::from(depth).min(self.depths.len() - 1)],
            Tone::Smaller => self.smaller,
            // As imagens deste teste são de uma leitura só.
            Tone::Grew | Tone::Shrank | Tone::Same | Tone::Unknown => self.undated,
        }
    }
}
