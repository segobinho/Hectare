//! Opções da leitura, em Configurações.

use crate::Reader;
use gpui_kit::{
    App, Context, Div, Entity, ParentElement as _, SharedString, Styled as _,
    assets::IconName,
    component::{Icon, h_flex, switch::Switch, v_flex},
    prelude::FluentBuilder as _,
};
use hectare_design::{
    ActiveDesign as _, Part, Space, TextSize,
    components::{button, option_row, path_text},
};
use rust_i18n::t;
use std::{borrow::Cow, path::Path};

/// Linhas da página "Leitura".
pub fn reading_options(reader: &Entity<Reader>, cx: &App) -> Div {
    let design = cx.design();
    let ignored = &reader.read(cx).preferences().ignored;
    let summary = match ignored.len() {
        0 => t!("ignored.none"),
        1 => t!("ignored.one"),
        count => t!("ignored.many", count = count),
    };
    let detail = SharedString::from(format!("{summary} {}", t!("ignored.when")));
    let add = {
        let reader = reader.clone();
        button("add-ignored", t!("ignored.add"), cx)
            .icon(Icon::new(IconName::Plus))
            .on_click(move |_, _, cx| reader.update(cx, Reader::choose_ignored))
    };
    v_flex()
        .w_full()
        .text_size(design.text(TextSize::Page))
        .when(cfg!(windows), |this| {
            let text = (t!("fast.option_title"), t!("fast.option_detail"));
            this.child(fast_read_row(reader, text, cx))
        })
        .child(follow_row(reader, cx))
        .child(option_row(t!("ignored.title"), Some(detail), add, cx))
        .children(
            ignored
                .iter()
                .enumerate()
                .map(|(index, path)| ignored_row(reader, index, path, cx)),
        )
}

fn ignored_row(reader: &Entity<Reader>, index: usize, path: &Path, cx: &App) -> Div {
    let design = cx.design();
    let text = path.display().to_string();
    let (reader, path) = (reader.clone(), path.to_owned());
    h_flex()
        .w_full()
        .gap(design.space(Space::Small))
        .py(design.space(Space::Small))
        .border_b_1()
        .border_color(design.colors.divider)
        .child(
            Icon::new(IconName::Folder)
                .size(design.part(Part::Icon))
                .text_color(design.colors.muted),
        )
        .child(path_text(text.clone()).flex_1())
        .child(
            button(("remove-ignored", index), t!("ignored.remove"), cx)
                .accessibility_label(t!("ignored.remove_named", path = text))
                .on_click(move |_, _, cx| {
                    reader.update(cx, |reader, cx| {
                        reader.change_preferences(cx, |preferences| {
                            preferences.ignored.retain(|ignored| *ignored != path);
                        });
                    });
                }),
        )
}

/// A escolha da leitura rápida, que aparece no início e em Configurações.
pub(crate) fn fast_read_row(
    reader: &Entity<Reader>,
    (title, detail): (Cow<'static, str>, Cow<'static, str>),
    cx: &App,
) -> Div {
    let is_on = reader.read(cx).preferences().fast_read;
    let change = |reader: &mut Reader, is_on, cx: &mut Context<'_, Reader>| {
        reader.change_preferences(cx, |preferences| preferences.fast_read = is_on);
    };
    switch_row(reader, "fast-read", (title, detail), is_on, change, cx)
}

fn follow_row(reader: &Entity<Reader>, cx: &App) -> Div {
    let is_on = reader.read(cx).preferences().follow;
    let text = (t!("live.option_title"), t!("live.option_detail"));
    switch_row(reader, "follow", text, is_on, Reader::set_follow, cx)
}

fn switch_row(
    reader: &Entity<Reader>,
    id: &'static str,
    (title, detail): (Cow<'static, str>, Cow<'static, str>),
    is_on: bool,
    change: impl Fn(&mut Reader, bool, &mut Context<'_, Reader>) + 'static,
    cx: &App,
) -> Div {
    let reader = reader.clone();
    let switch = Switch::new(id)
        .checked(is_on)
        .accessibility_label(title.clone())
        .on_change(move |is_on, _, cx| {
            reader.update(cx, |reader, cx| change(reader, *is_on, cx));
        });
    option_row(title, Some(detail.into()), switch, cx)
}
