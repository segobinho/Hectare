//! Andamento da leitura, entre as abas e a tabela.

use crate::Reader;
use gpui_kit::{
    App, Div, Entity, FontWeight, ParentElement as _, SharedString, Styled as _,
    component::{h_flex, v_flex},
    div,
    prelude::FluentBuilder as _,
};
use hectare_core::ByteSize;
use hectare_design::{
    ActiveDesign as _, Language, Space, TextSize,
    components::{meter, path_text},
};
use hectare_scan::{Progress, UsedEngine};
use hectare_session::Session;
use rust_i18n::t;

/// Mostra o andamento, se houver uma leitura.
pub fn progress_band(reader: &Entity<Reader>, session: &Entity<Session>, cx: &App) -> Option<Div> {
    let (progress, expected) = reader.read(cx).progress()?;
    let design = cx.design();
    let colors = design.colors;
    let name = session.read(cx).place().map(|place| place.name.clone());
    let current = progress.current.as_ref();
    let current = current.map(|path| SharedString::from(path.to_string_lossy().into_owned()));
    let summary = h_flex()
        .gap(design.space(Space::Small))
        .child(
            div()
                .flex_shrink_0()
                .font_weight(FontWeight::SEMIBOLD)
                .child(t!("progress.title", name = name.unwrap_or_default()).into_owned()),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_color(colors.muted)
                .children(engine(progress.engine, reader.read(cx).is_waiting())),
        )
        .child(
            path_text(current.unwrap_or_default())
                .flex_1()
                .text_color(colors.muted),
        )
        .child(
            div()
                .flex_shrink_0()
                .child(amount(progress, expected, design.look.language)),
        );
    let band = v_flex()
        .w_full()
        .flex_shrink_0()
        .gap(design.space(Space::Small))
        .px(design.space(Space::Medium))
        .py(design.space(Space::Small))
        .border_b_1()
        .border_color(colors.divider)
        .text_size(design.text(TextSize::Body))
        .child(summary)
        .when_some(expected, |this, expected| {
            let fraction = progress.disk.bytes() as f64 / expected.bytes().max(1) as f64;
            this.child(meter(fraction as f32, colors.divider, colors.fill, cx))
        });
    Some(band)
}

/// Orientação do rodapé durante a leitura.
#[must_use]
pub fn reading_hint(reader: &Entity<Reader>, cx: &App) -> Option<SharedString> {
    let is_reading = reader.read(cx).is_reading();
    is_reading.then(|| t!("progress.hint").into())
}

fn engine(engine: Option<UsedEngine>, is_waiting: bool) -> Option<SharedString> {
    let text = match engine {
        Some(UsedEngine::Mft) => t!("engine.fast"),
        Some(UsedEngine::Folders) => t!("engine.common"),
        None if is_waiting => t!("engine.waiting"),
        None => return None,
    };
    Some(text.into())
}

fn amount(progress: &Progress, expected: Option<ByteSize>, language: Language) -> SharedString {
    let items = language.count(progress.items);
    let disk = language.size(progress.disk);
    match expected {
        Some(total) => t!(
            "progress.amount_of",
            items = items,
            disk = disk,
            total = language.size(total)
        ),
        None => t!("progress.amount", items = items, disk = disk),
    }
    .into()
}
