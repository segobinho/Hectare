//! As cores do tema, prontas para o GPUI desenhar.

use crate::{
    color::Color,
    theme::{KINDS, Palette},
};
use gpui_kit::{Hsla, Rgba};

#[cfg(test)]
mod tests;

/// Cores prontas para desenhar. As funções são as de [`Palette`].
#[derive(Clone, Copy, Debug)]
#[expect(missing_docs, reason = "cada campo está descrito em `Palette`")]
pub struct Colors {
    pub bar: Hsla,
    pub bar_text: Hsla,
    pub bar_muted: Hsla,
    pub bar_border: Hsla,
    pub bar_success: Hsla,
    pub bar_warning: Hsla,
    pub background: Hsla,
    pub panel: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub border: Hsla,
    pub divider: Hsla,
    pub accent: Hsla,
    pub accent_text: Hsla,
    pub selection: Hsla,
    pub selection_text: Hsla,
    pub fill: Hsla,
    pub focus: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
    pub danger_text: Hsla,
    pub chart: ChartColors,
}

/// Cor cheia e a do texto sobre ela.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swatch {
    /// A cor da forma.
    pub fill: Hsla,
    /// Preto ou branco, o que se lê melhor.
    pub text: Hsla,
}

/// Quantos passos tem a cor de idade e de nível.
pub const STEPS: usize = 5;

/// Cores dos gráficos.
#[derive(Clone, Copy, Debug)]
pub struct ChartColors {
    /// Fundo das pastas abertas. As de dentro alternam entre os dois.
    pub folders: [Hsla; 2],
    /// Um por tipo de arquivo, na ordem da legenda.
    pub kinds: [Swatch; KINDS],
    /// O que mudou entre duas datas: novo ou maior, menor e igual.
    pub changes: [Swatch; 3],
    /// Idade e nível: uma cor só, da mais fraca à mais forte.
    pub steps: [Swatch; STEPS],
    /// O que não tem cor própria, como a soma dos itens menores. Usa também o
    /// contorno, para não parecer mais um passo da escala.
    pub neutral: Swatch,
    /// Contorno do que não tem cor própria.
    pub neutral_border: Hsla,
}

/// Contraste mínimo entre uma forma e o que está atrás dela.
const VISIBLE: f32 = 3.;

/// Fundos em que uma forma do gráfico pode ficar.
fn behind(palette: &Palette) -> [Color; 3] {
    let folder = palette.chart_folder;
    // Na direção do fundo, para as formas não perderem contraste.
    let inner = folder.mix(palette.background, 0.6);
    [palette.background, folder, inner]
}

/// Texto sobre uma forma. Em um tom médio, só o preto puro chega ao contraste
/// de leitura.
fn text_on(color: Color) -> Color {
    let ink = color.ink();
    if color.contrast(ink) >= 4.5 {
        ink
    } else {
        Color::new(0, 0, 0)
    }
}

/// Da primeira mistura que se destaca do fundo até perto da cor do texto.
fn steps(palette: &Palette) -> [Color; STEPS] {
    let is_visible = |color: Color| {
        behind(palette)
            .iter()
            .all(|back| color.contrast(*back) >= VISIBLE)
    };
    let first = (0_u8..=100)
        .map(|percent| palette.divider.mix(palette.fill, f32::from(percent) / 100.))
        .find(|&color| is_visible(color))
        .unwrap_or(palette.fill);
    let last = palette.fill.mix(palette.text, 0.6);
    std::array::from_fn(|step| first.mix(last, step as f32 / (STEPS - 1) as f32))
}

impl From<&Palette> for ChartColors {
    fn from(palette: &Palette) -> Self {
        let swatch = |color: Color| Swatch {
            fill: hsla(color),
            text: hsla(text_on(color)),
        };
        let [_, outer, inner] = behind(palette);
        Self {
            folders: [hsla(outer), hsla(inner)],
            kinds: palette.kinds.map(swatch),
            changes: palette.changes.map(swatch),
            steps: steps(palette).map(swatch),
            neutral: Swatch {
                fill: hsla(palette.divider),
                text: hsla(palette.text),
            },
            neutral_border: hsla(palette.border),
        }
    }
}

impl From<&Palette> for Colors {
    fn from(palette: &Palette) -> Self {
        Self {
            bar: hsla(palette.bar),
            bar_text: hsla(palette.bar_text),
            bar_muted: hsla(palette.bar_muted),
            bar_border: hsla(palette.bar_border),
            bar_success: hsla(palette.bar_success),
            bar_warning: hsla(palette.bar_warning),
            background: hsla(palette.background),
            panel: hsla(palette.panel),
            text: hsla(palette.text),
            muted: hsla(palette.muted),
            border: hsla(palette.border),
            divider: hsla(palette.divider),
            accent: hsla(palette.accent),
            accent_text: hsla(palette.accent_text),
            selection: hsla(palette.selection),
            selection_text: hsla(palette.selection_text),
            fill: hsla(palette.fill),
            focus: hsla(palette.focus),
            success: hsla(palette.success),
            warning: hsla(palette.warning),
            danger: hsla(palette.danger),
            danger_text: hsla(palette.danger_text),
            chart: ChartColors::from(palette),
        }
    }
}

pub(crate) fn hsla(color: Color) -> Hsla {
    let [r, g, b] = color.channels();
    Rgba { r, g, b, a: 1. }.into()
}
