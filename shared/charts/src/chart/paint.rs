//! Desenho do gráfico. Tudo é pintado em um elemento só: um elemento por forma
//! custaria mais do que o próprio gráfico.

use super::drawing::{Drawing, Shapes};
use gpui_kit::{
    App, BorderStyle, Bounds, ContentMask, Hsla, PathBuilder, Pixels, SharedString, Window, point,
    quad, size,
};
use hectare_design::{ActiveDesign as _, Colors, Corner, STEPS, Swatch};
use hectare_viz::{Arc as Slice, Cell, Key, Rect, Tile, Tone};
use pen::{Pen, inset, path, place};
use rust_i18n::t;

mod pen;

/// Uma passagem de um gráfico para outro, de 0 a 1.
#[derive(Clone, Copy)]
pub(super) struct Passage<'a> {
    pub from: &'a Drawing,
    pub progress: f32,
}

/// Uma forma que pode virar outra.
trait Blend: Copy {
    fn blend(self, to: Self, amount: f32) -> Self;

    /// A mesma forma, `distance` pixels mais abaixo.
    fn lowered(self, distance: f32) -> Self;
}

fn between(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount
}

impl Blend for Tile {
    fn blend(self, to: Self, amount: f32) -> Self {
        let [from, end] = [self.rect, to.rect];
        Self {
            rect: Rect {
                left: between(from.left, end.left, amount),
                top: between(from.top, end.top, amount),
                right: between(from.right, end.right, amount),
                bottom: between(from.bottom, end.bottom, amount),
            },
            ..to
        }
    }

    fn lowered(self, distance: f32) -> Self {
        Self {
            rect: Rect {
                top: self.rect.top + distance,
                bottom: self.rect.bottom + distance,
                ..self.rect
            },
            ..self
        }
    }
}

impl Blend for Slice {
    fn blend(self, to: Self, amount: f32) -> Self {
        Self {
            start: between(self.start, to.start, amount),
            end: between(self.end, to.end, amount),
            inner: between(self.inner, to.inner, amount),
            outer: between(self.outer, to.outer, amount),
        }
    }

    /// O centro é sempre o do espaço, então o anel não tem para onde ir.
    fn lowered(self, _: f32) -> Self {
        self
    }
}

/// Cor de um significado. O segundo valor diz se a forma leva contorno.
pub(super) fn swatch(tone: Tone, colors: &Colors) -> (Swatch, bool) {
    let chart = &colors.chart;
    match tone {
        Tone::Kind(kind) => (chart.kinds[kind as usize], false),
        Tone::Age(age) => (chart.steps[age as usize], false),
        // A pasta aberta é o nível zero e não é pintada.
        Tone::Depth(depth) => {
            let step = usize::from(depth).saturating_sub(1).min(STEPS - 1);
            (chart.steps[step], false)
        }
        Tone::Grew => (chart.changes[0], false),
        Tone::Shrank => (chart.changes[1], false),
        Tone::Same => (chart.changes[2], false),
        Tone::Undated | Tone::Smaller | Tone::Unknown => (chart.neutral, true),
    }
}

/// Nome de uma forma.
pub(super) fn name(drawing: &Drawing, key: Key, count: u32, cx: &App) -> SharedString {
    match key {
        Key::Item(id) => {
            let name = drawing.tree.get(id).map(|entry| entry.name());
            String::from_utf8_lossy(name.unwrap_or_default())
                .into_owned()
                .into()
        }
        Key::Smaller(_) if count == 1 => t!("chart.smaller.one").into(),
        Key::Smaller(_) => {
            let count = cx.design().look.language.count(u64::from(count));
            t!("chart.smaller.many", count = count).into()
        }
    }
}

/// Pinta o gráfico inteiro.
pub(super) fn chart(
    drawing: &Drawing,
    passage: Option<Passage<'_>>,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let mask = ContentMask { bounds };
    // Quando a faixa do disco entra ou sai, o espaço muda por cima. Até o novo
    // cálculo chegar, o gráfico fica onde estava.
    let area = drawing.request.area;
    let area = size(area.width.into(), area.height.into());
    let bounds = Bounds::new(point(bounds.left(), bounds.bottom() - area.height), area);
    window.with_content_mask(Some(mask), |window| {
        let mut pen = Pen::new(drawing, bounds, window, cx);
        match (&*drawing.shapes, passage) {
            (Shapes::Treemap(chart), None) => {
                for (cell, tone) in chart.cells().iter().zip(&drawing.tones) {
                    pen.tile(cell, cell.shape, *tone, 1.);
                }
                for (cell, tone) in chart.cells().iter().zip(&drawing.tones) {
                    pen.tile_text(cell, *tone, 1.);
                }
            }
            (Shapes::Sunburst(chart), None) => {
                for (cell, tone) in chart.cells().iter().zip(&drawing.tones) {
                    pen.slice(cell, cell.shape, *tone, 1.);
                }
                for (cell, tone) in chart.cells().iter().zip(&drawing.tones) {
                    pen.slice_text(cell, *tone, 1.);
                }
            }
            (Shapes::Treemap(chart), Some(passage)) => {
                let Shapes::Treemap(old) = &*passage.from.shapes else {
                    return;
                };
                let steps = steps(drawing, chart.cells(), old.cells(), passage);
                for (cell, shape, tone, alpha) in steps {
                    pen.tile(cell, shape, tone, alpha);
                }
                for (cell, tone) in chart.cells().iter().zip(&drawing.tones) {
                    pen.tile_text(cell, *tone, passage.progress.powi(3));
                }
            }
            (Shapes::Sunburst(chart), Some(passage)) => {
                let Shapes::Sunburst(old) = &*passage.from.shapes else {
                    return;
                };
                let steps = steps(drawing, chart.cells(), old.cells(), passage);
                for (cell, shape, tone, alpha) in steps {
                    pen.slice(cell, shape, tone, alpha);
                }
                for (cell, tone) in chart.cells().iter().zip(&drawing.tones) {
                    pen.slice_text(cell, *tone, passage.progress.powi(3));
                }
            }
        }
    });
}

/// O que pintar no meio de uma passagem: primeiro o que está saindo, depois o
/// gráfico novo, com cada forma a caminho do lugar dela.
fn steps<'a, S: Blend>(
    drawing: &'a Drawing,
    new: &'a [Cell<S>],
    old: &'a [Cell<S>],
    passage: Passage<'a>,
) -> impl Iterator<Item = (&'a Cell<S>, S, Tone, f32)> {
    let Passage { from, progress } = passage;
    let lower = drawing.request.area.height - from.request.area.height;
    let leaving = old
        .iter()
        .zip(&from.tones)
        .filter(|(cell, _)| drawing.position(cell.key).is_none())
        .map(move |(cell, tone)| (cell, cell.shape.lowered(lower), *tone, 1. - progress));
    let arriving =
        new.iter()
            .zip(&drawing.tones)
            .map(move |(cell, tone)| match from.position(cell.key) {
                Some(before) => {
                    let shape = old[before].shape.lowered(lower).blend(cell.shape, progress);
                    (cell, shape, *tone, 1.)
                }
                None => (cell, cell.shape, *tone, progress),
            });
    leaving.chain(arriving)
}

/// Contorna uma forma, por dentro da borda dela.
pub(super) fn outline(
    drawing: &Drawing,
    position: usize,
    color: Hsla,
    width: Pixels,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    match &*drawing.shapes {
        Shapes::Treemap(chart) => {
            let Some(cell) = chart.cells().get(position) else {
                return;
            };
            let area = place(cell.shape.rect, 0., bounds, window.scale_factor());
            let corner = cx.design().corner(Corner::Small);
            let thin = width.min(area.size.width / 2.).min(area.size.height / 2.);
            let clear = color.opacity(0.);
            window.paint_quad(quad(area, corner, clear, thin, color, BorderStyle::Solid));
        }
        Shapes::Sunburst(chart) => {
            if let Some(cell) = chart.cells().get(position) {
                let inside = inset(cell.shape, f32::from(width) / 2.);
                if let Some(path) = path(inside, bounds.center(), PathBuilder::stroke(width)) {
                    window.paint_path(path, color);
                }
            }
        }
    }
}
