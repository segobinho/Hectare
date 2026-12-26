//! Rodapé com o item selecionado e o que dá para fazer com ele.

use gpui_kit::{
    App, Div, Entity, FontWeight, InteractiveElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, component::h_flex, div,
    prelude::FluentBuilder as _,
};
use hectare_core::{EntryKind, ItemPath};
use hectare_design::{ActiveDesign as _, Part, Space, TextSize, components::button};
use hectare_session::{Content, Session};
use rust_i18n::t;

/// Desenha o rodapé. Sem seleção, mostra `hint` ou uma orientação.
pub fn selection_bar(session: &Entity<Session>, hint: Option<SharedString>, cx: &App) -> Div {
    let design = cx.design();
    let colors = design.colors;
    let state = session.read(cx);
    let selected = state.selected();
    let folder = selected.filter(|path| can_enter(state.content(), path));
    h_flex()
        .w_full()
        .flex_shrink_0()
        .h(design.part(Part::Footer))
        .px(design.space(Space::Medium))
        .gap(design.space(Space::Medium))
        .border_t_1()
        .border_color(colors.divider)
        .bg(colors.panel)
        .text_size(design.text(TextSize::Body))
        .map(|this| match selected {
            None => {
                let text = hint.unwrap_or_else(|| t!("selection.none").into());
                this.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(colors.muted)
                        .child(text),
                )
            }
            Some(path) => {
                let name = String::from_utf8_lossy(path.name()).into_owned();
                let full = state.full_path(path).unwrap_or_default();
                this.child(
                    div()
                        .id("selected-name")
                        .test_support()
                        .aria_label(name.clone())
                        .flex_shrink_0()
                        .max_w(design.digits(NAME))
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(colors.muted)
                        .child(full),
                )
            }
        })
        .when_some(folder.cloned(), |this, folder| {
            let session = session.clone();
            this.child(
                button("enter-folder", t!("menu.enter"), cx).on_click(move |_, _, cx| {
                    session.update(cx, |session, cx| session.enter(folder.clone(), cx));
                }),
            )
        })
}

/// Maior largura do nome, em algarismos. O caminho completo vem logo depois.
const NAME: u16 = 26;

fn can_enter(content: &Content, path: &ItemPath) -> bool {
    match content {
        Content::Empty => false,
        Content::Ready(tree) => tree
            .find(path)
            .and_then(|id| tree.get(id))
            .is_some_and(|entry| entry.kind() == EntryKind::Dir && !entry.is_ignored()),
        Content::Live(preview) => preview
            .folders
            .iter()
            .filter(|folder| path.parent().as_ref() == Some(&folder.path))
            .flat_map(|folder| &folder.items)
            .any(|item| *item.name == *path.name() && item.kind == EntryKind::Dir && !item.ignored),
    }
}
