//! Botões da limpeza no rodapé das outras telas.

use gpui_kit::{
    App, Entity, Styled as _,
    assets::IconName,
    component::{Disableable as _, Icon, button::Button},
};
use hectare_core::ItemPath;
use hectare_design::{
    ActiveDesign as _,
    components::{button, primary_button},
};
use hectare_session::{Listed, OpenCleanup, Session, ToggleCleanup};
use rust_i18n::t;

/// O que dá para fazer com o item selecionado, e o botão que abre a lista. Em uma
/// leitura salva não há nenhum.
pub fn cleanup_buttons(
    session: &Entity<Session>,
    selected: Option<ItemPath>,
    cx: &App,
) -> Vec<Button> {
    let state = session.read(cx);
    if state.taken().is_some() {
        return Vec::new();
    }
    let mut buttons = Vec::new();
    if let Some(item) = selected {
        let listed = state.cleanup().status(&item);
        let toggle = match listed {
            Listed::Yes => button("toggle-cleanup", t!("button.remove"), cx),
            Listed::No | Listed::Inside => primary_button("toggle-cleanup", t!("button.add"), cx),
        };
        buttons.push(
            toggle
                .flex_shrink_0()
                .disabled(!state.can_clean() || listed == Listed::Inside)
                .on_click(move |_, window, cx| {
                    window.dispatch_action(Box::new(ToggleCleanup(item.clone())), cx);
                }),
        );
    }
    let label = match state.cleanup().len() {
        0 => t!("button.empty"),
        count => {
            let count = cx.design().look.language.count(count as u64);
            t!("button.count", count = count)
        }
    };
    buttons.push(
        button("open-cleanup", label, cx)
            .flex_shrink_0()
            .icon(Icon::new(IconName::Trash))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenCleanup), cx)),
    );
    buttons
}
