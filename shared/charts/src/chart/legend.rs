//! O que cada cor quer dizer.

use super::{Charts, Coloring, paint::swatch};
use gpui_kit::{App, Div, ParentElement as _, SharedString, Styled as _, component::h_flex};
use hectare_core::{Age, FileKind};
use hectare_design::{ActiveDesign as _, Language, STEPS, Space, TextSize, components::sample};
use hectare_viz::Tone;
use rust_i18n::t;

impl Charts {
    /// Legenda da cor escolhida. As cores que só aparecem às vezes entram
    /// quando existem no gráfico.
    #[must_use]
    pub fn legend(&self, cx: &App) -> Div {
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
                self.entries(found, design.look.language)
                    .into_iter()
                    .map(|(tone, name)| entry(tone, name, cx)),
            )
    }

    fn entries(&self, found: &[Tone], language: Language) -> Vec<(Tone, SharedString)> {
        if self.differences.is_some() {
            changes(found)
        } else {
            entries(self.coloring, found, language)
        }
    }
}

fn entry(tone: Tone, name: SharedString, cx: &App) -> Div {
    let design = cx.design();
    let (swatch, is_outlined) = swatch(tone, &design.colors);
    let outline = is_outlined.then_some(design.colors.chart.neutral_border);
    h_flex()
        .gap(design.space(Space::Small) / 1.5)
        .child(sample(swatch.fill, outline, cx))
        .child(name)
}

/// Cores e nomes, na ordem em que aparecem.
pub(super) fn entries(
    coloring: Coloring,
    found: &[Tone],
    language: Language,
) -> Vec<(Tone, SharedString)> {
    let mut entries: Vec<(Tone, SharedString)> = match coloring {
        Coloring::Kind => FileKind::ALL
            .map(|kind| (Tone::Kind(kind), language.kind(kind).into()))
            .into(),
        Coloring::Age => Age::ALL
            .map(|age| (Tone::Age(age), language.age(age).into()))
            .into(),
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

/// Cores do que mudou entre duas datas.
pub(super) fn changes(found: &[Tone]) -> Vec<(Tone, SharedString)> {
    let mut entries = vec![
        (Tone::Grew, t!("legend.grew").into()),
        (Tone::Shrank, t!("legend.shrank").into()),
        (Tone::Same, t!("legend.same").into()),
    ];
    if found.contains(&Tone::Unknown) {
        entries.push((Tone::Unknown, t!("legend.unknown").into()));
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
