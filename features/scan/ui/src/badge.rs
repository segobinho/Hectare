//! Sinal na barra do topo de que a tela acompanha o disco.

use crate::{Reader, reader::Following};
use gpui_kit::{
    App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _,
    component::{h_flex, tooltip::Tooltip},
    div,
    prelude::FluentBuilder as _,
};
use hectare_design::{ActiveDesign as _, Space, TextSize};
use hectare_scan::Watch;
use rust_i18n::t;

/// "Ao vivo" ou "Pausado". Não há sinal quando o disco não é acompanhado.
pub fn following_badge(reader: &Entity<Reader>, cx: &App) -> Option<impl IntoElement> {
    let design = cx.design();
    let colors = design.colors;
    let (color, label) = match reader.read(cx).following() {
        Following::Off => return None,
        Following::On => (colors.bar_success, t!("live.on")),
        Following::Paused | Following::Lost { .. } => (colors.bar_warning, t!("live.paused")),
    };
    let is_partial = !Watch::COVERS_EVERYTHING && reader.read(cx).following() == Following::On;
    let badge = h_flex()
        .id("following")
        .test_support()
        .role(Role::Status)
        .aria_label(label.clone())
        .flex_shrink_0()
        .gap(design.space(Space::Small))
        .text_size(design.text(TextSize::Body))
        .text_color(colors.bar_muted)
        .child(
            div()
                .size(design.space(Space::Small))
                .rounded_full()
                .bg(color),
        )
        .child(label.into_owned())
        .when(is_partial, |this| {
            this.tooltip(|window, cx| {
                Tooltip::new(t!("live.visible_only").into_owned()).build(window, cx)
            })
        });
    Some(badge)
}
