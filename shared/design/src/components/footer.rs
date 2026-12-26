use crate::{ActiveDesign as _, Part, Space, TextSize};
use gpui_kit::{
    App, Div, FontWeight, InteractiveElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, component::h_flex, div,
    prelude::FluentBuilder as _,
};

/// Rodapé da janela, vazio.
pub fn footer(cx: &App) -> Div {
    let design = cx.design();
    let colors = design.colors;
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
}

/// Maior largura do destaque, em algarismos. O detalhe vem logo depois.
const TITLE: u16 = 26;

/// Texto do rodapé: um destaque, se houver, e o detalhe com o resto do espaço.
pub fn footer_text(title: Option<SharedString>, detail: impl Into<SharedString>, cx: &App) -> Div {
    let design = cx.design();
    h_flex()
        .flex_1()
        .min_w_0()
        .gap(design.space(Space::Medium))
        .when_some(title, |this, title| {
            this.child(
                div()
                    .id("footer-title")
                    .test_support()
                    .aria_label(title.clone())
                    .flex_shrink_0()
                    .max_w(design.digits(TITLE))
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(design.colors.muted)
                .child(detail.into()),
        )
}
