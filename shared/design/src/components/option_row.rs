use crate::{ActiveDesign as _, Space};
use gpui_kit::{
    App, Div, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _,
    component::{h_flex, v_flex},
    div,
    prelude::FluentBuilder as _,
};

/// Linha de configuração: nome, explicação e o controle à direita.
pub fn option_row(
    title: impl Into<SharedString>,
    detail: Option<SharedString>,
    control: impl IntoElement,
    cx: &App,
) -> Div {
    let design = cx.design();
    h_flex()
        .w_full()
        .gap(design.space(Space::Large))
        .py(design.space(Space::Medium))
        .border_b_1()
        .border_color(design.colors.divider)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(design.space(Space::Hair))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title.into()))
                .when_some(detail, |this, detail| {
                    this.child(div().text_color(design.colors.muted).child(detail))
                }),
        )
        .child(div().flex_shrink_0().child(control))
}
