//! Como cada forma e cada texto são pintados.

use super::{super::drawing::Drawing, name, swatch};
use gpui_kit::{
    App, Background, Bounds, FontWeight, Hsla, PathBuilder, Pixels, Point, ShapedLine,
    SharedString, TextAlign, TextRun, TruncateFrom, Window, fill, point, size,
};
use hectare_design::{ActiveDesign as _, Colors, Corner, TextSize};
use hectare_viz::{Arc as Slice, Cell, Key, Rect, Tile, Tone};
use rust_i18n::t;
use std::f32::consts::{PI, TAU};

/// Metade do espaço entre duas formas vizinhas.
const GAP: f32 = 1.;
/// Abaixo disto, a forma quase sumiria se perdesse o espaço inteiro.
const TINY: f32 = 4.;
/// Menor largura em que um nome cortado ainda diz alguma coisa.
const READABLE: f32 = 36.;

pub(super) struct Pen<'a> {
    drawing: &'a Drawing,
    bounds: Bounds<Pixels>,
    colors: Colors,
    corner: Pixels,
    scale: f32,
    window: &'a mut Window,
    cx: &'a mut App,
}

impl<'a> Pen<'a> {
    pub fn new(
        drawing: &'a Drawing,
        bounds: Bounds<Pixels>,
        window: &'a mut Window,
        cx: &'a mut App,
    ) -> Self {
        Self {
            drawing,
            bounds,
            colors: cx.design().colors,
            corner: cx.design().corner(Corner::Small),
            scale: window.scale_factor(),
            window,
            cx,
        }
    }

    pub fn tile(&mut self, cell: &Cell<Tile>, tile: Tile, tone: Tone, alpha: f32) {
        // A pasta aberta é o fundo da tela.
        if cell.depth == 0 {
            return;
        }
        let shortest = tile.rect.width().min(tile.rect.height());
        let gap = if shortest >= TINY { GAP } else { shortest / 8. };
        let area = place(tile.rect, gap, self.bounds, self.scale);
        let corner = self.corner.min(Pixels::from(shortest / 4.));
        let shape = if cell.is_open() {
            let folder = self.colors.chart.folders[usize::from(cell.depth + 1) % 2];
            let mut shape = fill(area, folder.opacity(alpha));
            shape.corner_radii = corner.into();
            shape
        } else {
            let (swatch, is_outlined) = swatch(tone, &self.colors);
            let mut shape = fill(area, swatch.fill.opacity(alpha));
            shape.corner_radii = corner.into();
            if is_outlined && shortest >= TINY {
                shape.border_widths = Pixels::from(1.).into();
                shape.border_color = self.colors.chart.neutral_border.opacity(alpha);
            }
            shape
        };
        self.window.paint_quad(shape);
    }

    /// Nome e tamanho, se couberem.
    pub fn tile_text(&mut self, cell: &Cell<Tile>, tone: Tone, alpha: f32) {
        if cell.depth == 0 {
            return;
        }
        let rect = cell.shape.rect;
        let small = self.cx.design().text(TextSize::Small);
        let line = small * LINE;
        let margin = Pixels::from(6.);
        let room = Pixels::from(rect.width()) - margin * 2.;
        if room < Pixels::from(READABLE) {
            return;
        }
        let left = self.bounds.left() + Pixels::from(rect.left) + margin;
        let top = self.bounds.top() + Pixels::from(rect.top);
        let name = name(self.drawing, cell.key, cell.count, self.cx);
        let size = self.number(cell);
        if cell.is_open() {
            let header = Pixels::from(cell.shape.header + cell.shape.padding);
            if cell.shape.header == 0. {
                return;
            }
            let (text, muted) = (self.colors.text, self.colors.muted);
            let bold = FontWeight::SEMIBOLD;
            let name = self.line(name, small, bold, text.opacity(alpha), room);
            let size = self.line(
                size.into(),
                small,
                FontWeight::NORMAL,
                muted.opacity(alpha),
                Pixels::MAX,
            );
            let top = top + (header - line) / 2. + Pixels::from(GAP);
            let space = Pixels::from(5.);
            let end = name.width() + space;
            self.write(&name, point(left, top), line);
            if end + size.width() <= room {
                self.write(&size, point(left + end, top), line);
            }
            return;
        }
        let height = Pixels::from(rect.height());
        let top = top + Pixels::from(4.);
        if height < line + Pixels::from(6.) {
            return;
        }
        let ink = swatch(tone, &self.colors).0.text.opacity(alpha);
        if self.drawing.request.differences.is_some() {
            // O nome fica na dica. Em cada forma, os olhos procuram o número.
            let size = self.line(size.into(), small, FontWeight::NORMAL, ink, Pixels::MAX);
            if size.width() <= room {
                self.write(&size, point(left, top), line);
            }
            return;
        }
        let name = self.line(name, small, FontWeight::NORMAL, ink, room);
        self.write(&name, point(left, top), line);
        if height >= line * 2. + Pixels::from(8.) {
            let size = self.line(size.into(), small, FontWeight::NORMAL, ink, Pixels::MAX);
            if size.width() <= room {
                self.write(&size, point(left, top + line), line);
            }
        }
    }

    /// O tamanho ou, no gráfico do que mudou, a diferença. Fica vazio se nada
    /// mudou.
    fn number(&self, cell: &Cell<Tile>) -> String {
        let language = self.cx.design().look.language;
        if self.drawing.request.differences.is_none() {
            return language.size(cell.size);
        }
        match self.drawing.difference(cell.key) {
            None | Some(0) => String::new(),
            Some(difference) => language.difference(difference),
        }
    }

    pub fn slice(&mut self, cell: &Cell<Slice>, slice: Slice, tone: Tone, alpha: f32) {
        // O centro mostra só o total.
        if cell.depth == 0 {
            return;
        }
        let (swatch, is_outlined) = swatch(tone, &self.colors);
        let center = self.bounds.center();
        let shape = inset(slice, GAP / 2.);
        let color: Background = swatch.fill.opacity(alpha).into();
        if let Some(path) = path(shape, center, PathBuilder::fill()) {
            self.window.paint_path(path, color);
        }
        let length = (slice.end - slice.start) * slice.outer;
        if is_outlined && length >= TINY {
            let pen = PathBuilder::stroke(Pixels::from(1.));
            if let Some(path) = path(inset(slice, GAP), center, pen) {
                let color = self.colors.chart.neutral_border.opacity(alpha);
                self.window.paint_path(path, color);
            }
        }
    }

    pub fn slice_text(&mut self, cell: &Cell<Slice>, tone: Tone, alpha: f32) {
        let small = self.cx.design().text(TextSize::Small);
        let line = small * LINE;
        let center = self.bounds.center();
        if cell.depth == 0 {
            self.total(cell, alpha);
            return;
        }
        let slice = cell.shape;
        let middle = f32::midpoint(slice.start, slice.end);
        let radius = f32::midpoint(slice.inner, slice.outer);
        let (across, along) = (middle.sin().abs(), middle.cos().abs());
        // Espaço de um texto na horizontal, entre as bordas do anel e as da
        // fatia.
        let ring = slice.outer - slice.inner - 8.;
        let arc = ((slice.end - slice.start).min(PI) * radius) - 6.;
        let height = (ring / along.max(0.01)).min(arc / across.max(0.01));
        let width = (ring / across.max(0.01)).min(arc / along.max(0.01));
        // Um texto largo em um anel curvo sairia pelas pontas.
        let width = width.min(ring * 1.6);
        if width < READABLE || Pixels::from(height) < line {
            return;
        }
        // Os anéis de fora têm muitos arquivos. Só as pastas têm nome.
        let is_item = matches!(cell.key, Key::Item(_));
        if !is_item || self.drawing.folder_of(cell.key).is_none() {
            return;
        }
        let ink = swatch(tone, &self.colors).0.text.opacity(alpha);
        let name = name(self.drawing, cell.key, cell.count, self.cx);
        let name = self.line(name, small, FontWeight::SEMIBOLD, ink, Pixels::from(width));
        let at = center + turned(middle, radius);
        self.write(
            &name,
            point(at.x - name.width() / 2., at.y - line / 2.),
            line,
        );
    }

    /// Total da pasta aberta, no centro do sunburst.
    fn total(&mut self, cell: &Cell<Slice>, alpha: f32) {
        let design = self.cx.design();
        let (large, small) = (design.text(TextSize::Title), design.text(TextSize::Small));
        let size = design.look.language.size(cell.size);
        let (text, muted) = (self.colors.text, self.colors.muted);
        let room = Pixels::from(cell.shape.outer * 1.8);
        let size = self.line(
            size.into(),
            large,
            FontWeight::SEMIBOLD,
            text.opacity(alpha),
            room,
        );
        let detail = self.line(
            t!("chart.total").into(),
            small,
            FontWeight::NORMAL,
            muted.opacity(alpha),
            room,
        );
        let center = self.bounds.center();
        let (first, second) = (large * LINE, small * LINE);
        let top = center.y - (first + second) / 2.;
        self.write(&size, point(center.x - size.width() / 2., top), first);
        let left = center.x - detail.width() / 2.;
        self.write(&detail, point(left, top + first), second);
    }

    /// Prepara uma linha de texto, cortada em `room`.
    fn line(
        &self,
        text: SharedString,
        size: Pixels,
        weight: FontWeight,
        color: Hsla,
        room: Pixels,
    ) -> ShapedLine {
        let mut font = self.window.text_style().font();
        font.weight = weight;
        // Um nome de arquivo pode ter quebra de linha no Linux.
        let text = if text.contains('\n') {
            text.replace('\n', " ").into()
        } else {
            text
        };
        let run = |len| TextRun {
            len,
            font: font.clone(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let system = self.window.text_system();
        let text = if room == Pixels::MAX {
            text
        } else {
            let mut wrapper = system.line_wrapper(font.clone(), size);
            let runs = [run(text.len())];
            wrapper
                .truncate_line(text, room, "…", &runs, TruncateFrom::End)
                .0
        };
        let runs = [run(text.len())];
        system.shape_line(text, size, &runs, None)
    }

    fn write(&mut self, line: &ShapedLine, at: Point<Pixels>, height: Pixels) {
        // Só falha se a letra não puder ser desenhada. O nome continua na dica
        // e na tabela.
        let _ = line.paint(at, height, TextAlign::Left, None, self.window, self.cx);
    }
}

/// Altura de uma linha, em relação à letra.
const LINE: f32 = 1.25;

/// Lugar de um retângulo na janela, em pixels inteiros do monitor.
pub(super) fn place(rect: Rect, gap: f32, bounds: Bounds<Pixels>, scale: f32) -> Bounds<Pixels> {
    let (left, top) = (f32::from(bounds.left()), f32::from(bounds.top()));
    let snap = |edge: f32| (edge * scale).round() / scale;
    let [x, right] = [rect.left + gap, rect.right - gap].map(|edge| snap(left + edge));
    let [y, bottom] = [rect.top + gap, rect.bottom - gap].map(|edge| snap(top + edge));
    let least = 1. / scale;
    Bounds::new(
        point(Pixels::from(x), Pixels::from(y)),
        size(
            Pixels::from((right - x).max(least)),
            Pixels::from((bottom - y).max(least)),
        ),
    )
}

/// Encolhe uma fatia para dentro, sem deixar que ela suma.
pub(super) fn inset(slice: Slice, by: f32) -> Slice {
    let ring = by.min((slice.outer - slice.inner) / 4.);
    let radius = f32::midpoint(slice.inner, slice.outer).max(1.);
    let angle = slice.end - slice.start;
    // Uma volta inteira não tem vizinhos.
    let turn = if angle >= TAU - 0.001 {
        0.
    } else {
        (by / radius).min(angle / 6.)
    };
    Slice {
        start: slice.start + turn,
        end: slice.end - turn,
        inner: slice.inner + ring,
        outer: slice.outer - ring,
    }
}

/// Ponto a `radius` do centro. Os ângulos começam no alto, em sentido horário.
fn turned(angle: f32, radius: f32) -> Point<Pixels> {
    let (across, up) = angle.sin_cos();
    point(Pixels::from(radius * across), Pixels::from(-radius * up))
}

/// Contorno de uma fatia. As curvas são feitas de retas curtas demais para se
/// ver, o que vale também para uma volta inteira.
pub(super) fn path(
    slice: Slice,
    center: Point<Pixels>,
    mut builder: PathBuilder,
) -> Option<gpui_kit::Path> {
    const STEP: f32 = TAU / 180.;
    let angle = slice.end - slice.start;
    let count = (angle / STEP).ceil().max(1.) as u16;
    let at = |step: u16| slice.start + angle * f32::from(step) / f32::from(count);
    builder.move_to(center + turned(slice.start, slice.outer));
    for step in 1..=count {
        builder.line_to(center + turned(at(step), slice.outer));
    }
    for step in (0..=count).rev() {
        builder.line_to(center + turned(at(step), slice.inner));
    }
    builder.close();
    builder.build().ok()
}
