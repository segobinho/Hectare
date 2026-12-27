//! As duas perguntas desta fatia: antes de excluir e antes de abrir a pasta.

use crate::Shelf;
use gpui_kit::{
    App, Entity, ParentElement as _, SharedString, Styled as _, Window,
    assets::IconName,
    component::{Icon, WindowExt as _, button::Button, h_flex},
    div,
};
use hectare_design::{
    ActiveDesign as _, Space,
    components::{button, danger_button, primary_button, question_dialog},
};
use hectare_snapshot::Saved;
use rust_i18n::t;
use std::rc::Rc;

/// Pergunta antes de excluir uma leitura salva.
pub(crate) fn ask_to_remove(
    shelf: &Entity<Shelf>,
    saved: &Saved,
    window: &mut Window,
    cx: &mut App,
) {
    let name = shelf.read(cx).name_of(saved);
    let date = (cx.design().look.language).date_and_time(saved.info.details.taken);
    let (shelf, path) = (shelf.clone(), saved.path.clone());
    ask(
        t!("remove.title").into(),
        t!("remove.detail", name = name, date = date).into(),
        |cx| danger_button("confirm-remove", t!("remove.go"), cx).icon(Icon::new(IconName::Trash)),
        move |cx| shelf.update(cx, |shelf, cx| shelf.remove(path.clone(), cx)),
        window,
        cx,
    );
}

/// Avisa o que há nos arquivos, antes que a pessoa os copie para outro lugar.
pub(crate) fn ask_to_open_folder(shelf: &Entity<Shelf>, window: &mut Window, cx: &mut App) {
    let shelf = shelf.clone();
    ask(
        t!("folder.title").into(),
        t!("folder.detail").into(),
        |cx| {
            primary_button("confirm-folder", t!("folder.go"), cx)
                .icon(Icon::new(IconName::FolderOpen))
        },
        move |cx| {
            if let Some(folder) = shelf.read(cx).folder() {
                cx.open_with_system(folder);
            }
        },
        window,
        cx,
    );
}

fn ask(
    title: SharedString,
    detail: SharedString,
    go: impl Fn(&App) -> Button + 'static,
    confirm: impl Fn(&mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let confirm = Rc::new(confirm);
    window.open_dialog(cx, move |dialog, _, cx| {
        let confirm = confirm.clone();
        question_dialog(dialog, cx)
            .title(title.clone())
            .child(div().child(detail.clone()))
            .footer(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap(cx.design().space(Space::Medium))
                    .child(
                        button("give-up", t!("ask.cancel"), cx)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(go(cx).on_click(move |_, window, cx| {
                        confirm(cx);
                        window.close_dialog(cx);
                    })),
            )
    });
}
