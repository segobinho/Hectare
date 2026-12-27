use crate::{ActiveDesign as _, Part, Space};
use gpui_kit::{
    App, Div, FontWeight, ParentElement as _, SharedString, Styled as _,
    assets::IconName,
    component::{Icon, v_flex},
    div,
};

/// Maior largura da explicação, em algarismos. Depois disto, ela quebra.
const WIDTH: u16 = 56;

/// O que aparece no lugar de uma lista sem itens.
pub fn empty_state(
    icon: IconName,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    cx: &App,
) -> Div {
    let design = cx.design();
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap(design.space(Space::Small))
        .text_color(design.colors.muted)
        .child(Icon::new(icon).size(design.part(Part::Picture)))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(design.colors.text)
                .child(title.into()),
        )
        .child(
            div()
                .max_w(design.digits(WIDTH))
                .text_center()
                .child(detail.into()),
        )
}
