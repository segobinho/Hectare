use crate::{ActiveDesign as _, Corner, Part, Space, TextSize};
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, InteractiveElement as _,
    IntoElement as _, ParentElement as _, Role, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, component::h_flex,
    div, prelude::FluentBuilder as _,
};

/// Aba da janela, com o traço embaixo da ativa.
pub fn tab(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    is_active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let design = cx.design();
    let colors = design.colors;
    let mark = if is_active {
        colors.accent
    } else {
        gpui_kit::transparent_black()
    };
    item(id, label, is_active, cx)
        .role(Role::Tab)
        .relative()
        .h_full()
        .text_color(if is_active { colors.text } else { colors.muted })
        .when(is_active, |this| this.font_weight(FontWeight::SEMIBOLD))
        .hover(|this| this.text_color(colors.text))
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(design.part(Part::Mark))
                .bg(mark),
        )
        .on_click(on_click)
        .test_support()
        .into_any_element()
}

/// Item do menu lateral.
pub fn side_item(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    is_active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let design = cx.design();
    let colors = design.colors;
    item(id, label, is_active, cx)
        .role(Role::Tab)
        .w_full()
        .h(design.part(Part::Row))
        .rounded(design.corner(Corner::Small))
        .when(is_active, |this| {
            this.bg(colors.accent).text_color(colors.accent_text)
        })
        .when(!is_active, |this| {
            this.hover(|this| this.bg(colors.text.opacity(0.08)))
        })
        .on_click(on_click)
        .test_support()
        .into_any_element()
}

/// O que as duas têm em comum. Enter e espaço também acionam o clique.
fn item(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    is_active: bool,
    cx: &App,
) -> Stateful<Div> {
    let design = cx.design();
    let focus = design.colors.focus;
    let label = label.into();
    h_flex()
        .id(id)
        .flex_shrink_0()
        .px(design.space(Space::Small))
        .border_1()
        .border_color(gpui_kit::transparent_black())
        .text_size(design.text(TextSize::Body))
        .cursor_pointer()
        .tab_index(0)
        .aria_label(label.clone())
        .aria_selected(is_active)
        .focus_visible(move |this| this.border_color(focus))
        .child(label)
}
