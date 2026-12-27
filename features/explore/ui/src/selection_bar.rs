//! Rodapé com o item selecionado e o que dá para fazer com ele.

use gpui_kit::{
    App, Div, Entity, ParentElement as _, SharedString, Styled as _, prelude::FluentBuilder as _,
};
use hectare_core::{EntryKind, ItemPath};
use hectare_design::components::{button, footer, footer_text};
use hectare_session::{Content, RevealItem, Session};
use rust_i18n::t;

/// Desenha o rodapé. Sem seleção, mostra `hint` ou uma orientação.
pub fn selection_bar(session: &Entity<Session>, hint: Option<SharedString>, cx: &App) -> Div {
    let state = session.read(cx);
    let selected = state.selected();
    let text = match selected {
        None => {
            let hint = hint.unwrap_or_else(|| t!("selection.none").into());
            footer_text(None, hint, cx)
        }
        Some(path) => {
            let name = String::from_utf8_lossy(path.name()).into_owned();
            let full = state.full_path(path).unwrap_or_default();
            footer_text(Some(name.into()), full, cx)
        }
    };
    footer(cx)
        .child(text)
        .when_some(selected.cloned(), |this, item| {
            // Entrar em uma pasta e abri-la em outro programa se confundiriam.
            let action = if can_enter(state.content(), &item) {
                let session = session.clone();
                button("enter-folder", t!("menu.enter"), cx).on_click(move |_, _, cx| {
                    session.update(cx, |session, cx| session.enter(item.clone(), cx));
                })
            } else {
                button("reveal", t!("selection.reveal"), cx).on_click(move |_, window, cx| {
                    window.dispatch_action(Box::new(RevealItem(item.clone())), cx);
                })
            };
            this.child(action.flex_shrink_0())
        })
}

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
