//! Dica com o que se sabe da forma embaixo do mouse.

use super::{Charts, drawing::Drawing, paint};
use gpui_kit::{
    AnyElement, App, FontWeight, IntoElement as _, ParentElement as _, SharedString, Styled as _,
    Window, anchored, component::v_flex, deferred, div, point,
};
use hectare_core::ByteSize;
use hectare_design::{ActiveDesign as _, Corner, Space, TextSize};
use hectare_viz::Key;
use rust_i18n::t;

/// Largura máxima, em algarismos. Um nome maior ocupa mais de uma linha.
const WIDTH: u16 = 44;

/// Textos da dica.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Tip {
    pub name: SharedString,
    pub lines: Vec<SharedString>,
}

impl Tip {
    pub fn of(drawing: &Drawing, position: usize, cx: &App) -> Option<Self> {
        let language = cx.design().look.language;
        let mark = drawing.mark(position)?;
        let total = drawing.mark(0).map_or(ByteSize::ZERO, |root| root.size);
        let size = language.size(mark.size);
        let share = language.percent(mark.size, total);
        let mut lines = vec![t!("chart.tip.size", size = size, share = share).into()];
        if drawing.request.differences.is_some() && matches!(mark.key, Key::Item(_)) {
            lines.push(match drawing.difference(mark.key) {
                None => t!("chart.tip.unknown").into(),
                Some(0) => t!("chart.tip.same").into(),
                Some(difference) => {
                    let difference = language.difference(difference);
                    t!("chart.tip.change", difference = difference).into()
                }
            });
        }
        match mark.key {
            Key::Item(id) => {
                let entry = drawing.tree.get(id)?;
                if drawing.folder_of(mark.key).is_some() {
                    let items = u64::from(entry.file_count()) + u64::from(entry.dir_count());
                    lines.push(match items {
                        1 => t!("chart.tip.items.one").into(),
                        _ => t!("chart.tip.items.many", count = language.count(items)).into(),
                    });
                }
                if let Some(modified) = entry.modified() {
                    let date = language.date(modified);
                    lines.push(t!("chart.tip.modified", date = date).into());
                }
            }
            Key::Smaller(folder) => {
                // Na pasta aberta, o nome já está no caminho.
                if position > 0 && drawing.around(position) != Some(0) {
                    let name = drawing.tree.get(folder)?.name();
                    let name = String::from_utf8_lossy(name);
                    lines.push(t!("chart.tip.inside", name = name).into());
                }
            }
        }
        Some(Self {
            name: paint::name(drawing, mark.key, mark.count, cx),
            lines,
        })
    }
}

impl Charts {
    /// A dica, ao lado do mouse e sempre dentro da janela.
    pub(super) fn tooltip(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        let tip = Tip::of(self.drawing(cx)?, self.hovered?, cx)?;
        let design = cx.design();
        let colors = design.colors;
        let space = design.space(Space::Medium);
        let view = window.viewport_size();
        let width = design.digits(WIDTH).min(view.width / 2.);
        let card = v_flex()
            .max_w(width)
            .p(design.space(Space::Small))
            .gap(design.space(Space::Hair))
            .rounded(design.corner(Corner::Control))
            .border_1()
            .border_color(colors.border)
            .bg(colors.background)
            .text_size(design.text(TextSize::Small))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text)
                    .child(tip.name),
            )
            .children(
                tip.lines
                    .into_iter()
                    .map(|line| div().text_color(colors.muted).child(line)),
            );
        let layer = anchored()
            .position(self.pointer + point(space, space))
            .snap_to_window_with_margin(design.space(Space::Small))
            .child(card);
        Some(deferred(layer).into_any_element())
    }
}
