use crate::{ActiveDesign as _, Corner, Part, Space, TextSize};
use gpui_kit::{
    App, ClickEvent, ElementId, FontWeight, Role, SharedString, Styled as _, Window,
    component::button::{Button, ButtonVariants as _},
    prelude::FluentBuilder as _,
};

/// Filtro que se liga e desliga com um clique, sem depender dos vizinhos.
pub fn chip(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    is_on: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Button {
    let design = cx.design();
    let colors = design.colors;
    Button::new(id)
        .ghost()
        .label(label)
        .role(Role::CheckBox)
        .toggled(is_on)
        .h(design.part(Part::Control))
        .px(design.space(Space::Medium))
        .rounded(design.corner(Corner::Control))
        .text_size(design.text(TextSize::Body))
        .font_weight(FontWeight::NORMAL)
        .border_1()
        .border_color(if is_on { colors.accent } else { colors.border })
        .when(is_on, |this| this.bg(colors.accent.opacity(0.24)))
        .when(!is_on, |this| this.text_color(colors.muted))
        .on_click(on_click)
}
