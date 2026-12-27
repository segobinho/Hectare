//! A faixa que acompanha uma leitura salva em todas as telas.

use crate::actions::{CompareWithNow, ReadNow};
use gpui_kit::{
    App, Div, Entity, ParentElement as _, Styled as _, assets::IconName, component::h_flex,
};
use hectare_design::{
    ActiveDesign as _, Space,
    components::{Tone, button, notice_band},
};
use hectare_session::Session;
use rust_i18n::t;

/// Diz de quando são os números, se eles não forem de agora.
pub fn dated_notice(session: &Entity<Session>, cx: &App) -> Option<Div> {
    let taken = session.read(cx).taken()?;
    let design = cx.design();
    let date = design.look.language.long_date(taken);
    let actions = h_flex()
        .flex_shrink_0()
        .gap(design.space(Space::Small))
        .child(
            button("compare-with-now", t!("dated.compare"), cx)
                .on_click(|_, window, cx| window.dispatch_action(Box::new(CompareWithNow), cx)),
        )
        .child(
            button("read-now", t!("dated.read"), cx)
                .on_click(|_, window, cx| window.dispatch_action(Box::new(ReadNow), cx)),
        );
    Some(notice_band(
        Tone::Warning,
        IconName::FileClock,
        t!("dated.title", date = date),
        t!("dated.detail"),
        actions,
        cx,
    ))
}
