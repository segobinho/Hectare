//! Desenho simples dos gráficos em SVG.

mod palette;

use hectare_core::{ByteSize, EntryKind, Tree};
use hectare_viz::{Arc, Cell, Chart, Key, Tile};
use std::{f32::consts::PI, fmt::Write};

pub use palette::{Palette, Rgb};

/// Largura dos gráficos.
pub const WIDTH: f32 = 680.0;
const MARGIN: f32 = 20.0;
const TOP: f32 = 140.0;
const BACKGROUND: Rgb = Rgb(0x19, 0x19, 0x19);
/// Largura aproximada de uma letra.
const LETTER: f32 = 7.4;

struct Svg {
    text: String,
}

fn hex(Rgb(red, green, blue): Rgb) -> String {
    format!("#{red:02x}{green:02x}{blue:02x}")
}

/// Branco ou quase preto, o que der mais contraste.
fn ink(Rgb(red, green, blue): Rgb) -> &'static str {
    let light = u32::from(red) * 299 + u32::from(green) * 587 + u32::from(blue) * 114;
    if light > 125_000 {
        "#191919"
    } else {
        "#ffffff"
    }
}

fn size_text(size: ByteSize) -> String {
    size.to_string().replace('.', ",")
}

/// Texto que cabe em `width`, com reticências se precisar.
fn fit(text: &str, width: f32) -> String {
    let room = (width / LETTER) as usize;
    if text.chars().count() <= room {
        return text.to_owned();
    }
    let short: String = text.chars().take(room.saturating_sub(1)).collect();
    format!("{short}…")
}

fn name<S>(tree: &Tree, cell: &Cell<S>) -> String {
    match cell.key {
        Key::Item(id) => String::from_utf8_lossy(tree.get(id).unwrap().name()).into_owned(),
        Key::Smaller(_) => format!("{} itens menores", cell.count),
    }
}

impl Svg {
    fn new(title: &str, legend: &[(&str, Rgb)], height: f32) -> Self {
        let mut svg = Self {
            text: String::new(),
        };
        let (width, height) = (WIDTH + 2.0 * MARGIN, TOP + height + MARGIN);
        svg.line(&format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" font-family="Segoe UI, Noto Sans, sans-serif" font-size="13">"#
        ));
        let fill = hex(BACKGROUND);
        svg.line(&format!(
            r#"<rect width="100%" height="100%" fill="{fill}"/>"#
        ));
        svg.write(
            MARGIN,
            40.0,
            title,
            r##"fill="#efefef" font-size="24" font-weight="600""##,
        );
        let note = "Dados inventados, calculados pelo Hectare. Não é o visual final.";
        svg.write(MARGIN, 66.0, note, r##"fill="#b5b5b5" font-size="16""##);
        let (mut x, mut y) = (MARGIN, 96.0);
        for (name, color) in legend {
            let width = 21.0 + name.chars().count() as f32 * 8.6 + 14.0;
            if x + width > WIDTH + MARGIN {
                (x, y) = (MARGIN, y + 26.0);
            }
            let (fill, top) = (hex(*color), y - 12.0);
            svg.line(&format!(
                r#"<rect x="{x:.1}" y="{top:.1}" width="14" height="14" rx="3" fill="{fill}"/>"#
            ));
            svg.write(x + 21.0, y, name, r##"fill="#efefef" font-size="16""##);
            x += width;
        }
        svg
    }

    fn line(&mut self, line: &str) {
        self.text.push_str(line);
        self.text.push('\n');
    }

    fn write(&mut self, x: f32, y: f32, text: &str, style: &str) {
        self.line(&format!(
            r#"<text x="{x:.1}" y="{y:.1}" {style}>{text}</text>"#
        ));
    }

    fn finish(mut self) -> String {
        self.line("</svg>");
        self.text
    }
}

pub fn treemap(
    title: &str,
    legend: &[(&str, Rgb)],
    tree: &Tree,
    chart: &Chart<Tile>,
    colors: &[Rgb],
) -> String {
    let height = chart.cells()[0].shape.rect.height();
    let mut svg = Svg::new(title, legend, height);
    for (cell, &color) in chart.cells().iter().zip(colors) {
        let rect = cell.shape.rect;
        let (width, height) = (rect.width(), rect.height());
        // A fresta entre os vizinhos é só do desenho.
        let gap = if width.min(height) > 3.0 { 0.5 } else { 0.1 };
        let color = match (cell.is_open(), cell.depth) {
            (false, _) => color,
            (true, 0) => BACKGROUND,
            (true, depth) if depth % 2 == 1 => Rgb(0x33, 0x33, 0x33),
            (true, _) => Rgb(0x44, 0x44, 0x44),
        };
        let (x, y) = (MARGIN + rect.left, TOP + rect.top);
        svg.line(&format!(
            r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{}" fill="{}"/>"#,
            x + gap,
            y + gap,
            width - 2.0 * gap,
            height - 2.0 * gap,
            if width.min(height) > 8.0 { 2 } else { 0 },
            hex(color),
        ));
        let (name, size) = (name(tree, cell), size_text(cell.size));
        if cell.shape.header > 0.0 {
            let full = format!("{name} · {size}");
            let fits = full.chars().count() as f32 * LETTER < width - 14.0;
            let text = if fits { full } else { fit(&name, width - 14.0) };
            svg.write(
                x + 7.0,
                y + 16.0,
                &text,
                r##"fill="#efefef" font-weight="600""##,
            );
        } else if !cell.is_open() && width > 88.0 && height > 38.0 {
            let style = format!(r#"fill="{}""#, ink(color));
            let bold = format!(r#"{style} font-weight="600""#);
            svg.write(x + 7.0, y + 17.0, &fit(&name, width - 14.0), &bold);
            svg.write(x + 7.0, y + 33.0, &size, &style);
        }
    }
    svg.finish()
}

pub fn sunburst(
    title: &str,
    legend: &[(&str, Rgb)],
    tree: &Tree,
    chart: &Chart<Arc>,
    colors: &[Rgb],
) -> String {
    let mut svg = Svg::new(title, legend, WIDTH);
    let (x, y) = (MARGIN + WIDTH / 2.0, TOP + WIDTH / 2.0);
    svg.line(&format!(
        r#"<g transform="translate({x} {y})" text-anchor="middle" font-weight="600">"#
    ));
    let root = &chart.cells()[0];
    let total = size_text(root.size);
    svg.write(0.0, 9.0, &total, r##"fill="#efefef" font-size="26""##);
    for (cell, &color) in chart.cells().iter().zip(colors).skip(1) {
        let arc = cell.shape;
        let is_dir = matches!(cell.key, Key::Item(id)
            if tree.get(id).unwrap().kind() == EntryKind::Dir);
        let (fill, border) = (hex(color), hex(BACKGROUND));
        let length = (arc.end - arc.start) * arc.inner;
        svg.line(&format!(
            r#"<path d="{}" fill="{fill}" fill-opacity="{}" stroke="{border}" stroke-width="{}"/>"#,
            path(arc),
            if is_dir { 0.82 } else { 1.0 },
            if length > 5.0 { 1.6 } else { 0.5 },
        ));
        let middle = f32::midpoint(arc.start, arc.end);
        let radius = f32::midpoint(arc.inner, arc.outer);
        let name = name(tree, cell);
        let room = arc.outer - arc.inner - 8.0;
        let fits = name.chars().count() as f32 * LETTER < room;
        if is_dir && fits && (arc.end - arc.start) * radius > 17.0 {
            let (x, y) = position(radius, middle);
            let turn = if middle > PI { 90.0 } else { -90.0 };
            let turn = middle.to_degrees() + turn;
            let ink = ink(color);
            let mut place = String::new();
            write!(place, "translate({x:.1} {y:.1}) rotate({turn:.0})").unwrap();
            svg.line(&format!(
                r#"<text transform="{place}" dy="4" fill="{ink}">{name}</text>"#
            ));
        }
    }
    svg.line("</g>");
    svg.finish()
}

fn position(radius: f32, angle: f32) -> (f32, f32) {
    (radius * angle.sin(), -radius * angle.cos())
}

fn path(arc: Arc) -> String {
    // Uma volta completa precisa de um fim diferente do começo.
    let end = arc.end.min(arc.start + 2.0 * PI - 0.001);
    let large = u8::from(end - arc.start > PI);
    let (inner, outer) = (arc.inner, arc.outer);
    let [a, b, c, d] = [
        position(outer, arc.start),
        position(outer, end),
        position(inner, end),
        position(inner, arc.start),
    ]
    .map(|(x, y)| format!("{x:.1} {y:.1}"));
    format!("M{a}A{outer:.1} {outer:.1} 0 {large} 1 {b}L{c}A{inner:.1} {inner:.1} 0 {large} 0 {d}Z")
}
