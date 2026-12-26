//! O que cada cor quer dizer.

use super::{Charts, Coloring, paint::swatch};
use gpui_kit::{
    App, Div, ParentElement as _, SharedString, Styled as _, component::h_flex, div,
    prelude::FluentBuilder as _,
};
use hectare_design::{ActiveDesign as _, Corner, Part, STEPS, Space, TextSize};
use hectare_viz::{Age, FileKind, Tone};
use rust_i18n::t;

impl Charts {
    /// Legenda da cor escolhida. As cores que só aparecem às vezes entram
    /// quando existem no gráfico.
    pub(crate) fn legend(&self, cx: &App) -> Div {
        let design = cx.design();
        let found = self
            .drawing(cx)
            .map(|drawing| &*drawing.tones)
            .unwrap_or_default();
        h_flex()
            .flex_shrink_0()
            .flex_wrap()
            .gap_x(design.space(Space::Medium))
            .gap_y(design.space(Space::Hair))
            .text_size(design.text(TextSize::Small))
            .text_color(design.colors.muted)
            .children(
                entries(self.coloring, found)
                    .into_iter()
                    .map(|(tone, name)| entry(tone, name, cx)),
            )
    }
}

fn entry(tone: Tone, name: SharedString, cx: &App) -> Div {
    let design = cx.design();
    let (swatch, is_outlined) = swatch(tone, &design.colors);
    h_flex()
        .gap(design.space(Space::Small) / 1.5)
        .child(
            div()
                .flex_shrink_0()
                .size(design.part(Part::Sample))
                .rounded(design.corner(Corner::Small))
                .bg(swatch.fill)
                .when(is_outlined, |this| {
                    this.border_1()
                        .border_color(design.colors.chart.neutral_border)
                }),
        )
        .child(name)
}

/// Cores e nomes, na ordem em que aparecem.
pub(super) fn entries(coloring: Coloring, found: &[Tone]) -> Vec<(Tone, SharedString)> {
    let mut entries: Vec<(Tone, SharedString)> = match coloring {
        Coloring::Kind => FileKind::ALL
            .map(|kind| (Tone::Kind(kind), kind_name(kind)))
            .into(),
        Coloring::Age => Age::ALL.map(|age| (Tone::Age(age), age_name(age))).into(),
        Coloring::Depth => depths(found),
    };
    if found.contains(&Tone::Undated) {
        entries.push((Tone::Undated, t!("legend.undated").into()));
    }
    if found.contains(&Tone::Smaller) {
        entries.push((Tone::Smaller, t!("legend.smaller").into()));
    }
    entries
}

/// Um nome por nível. Os mais fundos dividem a última cor.
fn depths(found: &[Tone]) -> Vec<(Tone, SharedString)> {
    let deepest = found.iter().filter_map(|tone| match tone {
        Tone::Depth(depth) => Some(*depth),
        _ => None,
    });
    let deepest = deepest.max().unwrap_or(1).max(1);
    let last = STEPS as u16;
    (1..=deepest.min(last))
        .map(|depth| {
            let name = if depth == last && deepest > last {
                t!("legend.depth.last", depth = depth)
            } else {
                t!("legend.depth.one", depth = depth)
            };
            (Tone::Depth(depth), name.into())
        })
        .collect()
}

fn kind_name(kind: FileKind) -> SharedString {
    match kind {
        FileKind::Video => t!("legend.video"),
        FileKind::Image => t!("legend.image"),
        FileKind::Audio => t!("legend.audio"),
        FileKind::Document => t!("legend.document"),
        FileKind::Archive => t!("legend.archive"),
        FileKind::Program => t!("legend.program"),
        FileKind::Code => t!("legend.code"),
        FileKind::Other => t!("legend.other"),
    }
    .into()
}

fn age_name(age: Age) -> SharedString {
    match age {
        Age::Month => t!("legend.month"),
        Age::HalfYear => t!("legend.half_year"),
        Age::Year => t!("legend.year"),
        Age::TwoYears => t!("legend.two_years"),
        Age::Older => t!("legend.older"),
    }
    .into()
}
