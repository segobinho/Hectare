use crate::{ActiveDesign as _, Corner, Part, Space, TextSize};
use gpui_kit::{
    App, Div, ElementId, FontWeight, ParentElement as _, Role, SharedString, Styled as _, Window,
    component::{
        Selectable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
    },
    prelude::FluentBuilder as _,
};
use std::rc::Rc;

/// Grupo de opções em que só uma vale.
///
/// `options` traz o valor, o identificador e o texto de cada uma. `choose` só é
/// chamada quando a escolha muda.
pub fn segmented<T: Copy + PartialEq + 'static>(
    options: impl IntoIterator<Item = (T, ElementId, SharedString)>,
    chosen: T,
    choose: impl Fn(T, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let design = cx.design();
    let colors = design.colors;
    let corner = design.corner(Corner::Control);
    let choose = Rc::new(choose);
    let options: Vec<_> = options.into_iter().collect();
    let last = options.len().saturating_sub(1);
    h_flex()
        .flex_wrap()
        .border_1()
        .border_color(colors.border)
        .rounded(corner)
        .children(
            options
                .into_iter()
                .enumerate()
                .map(|(index, (value, id, label))| {
                    let is_chosen = value == chosen;
                    let choose = choose.clone();
                    Button::new(id)
                        .ghost()
                        .label(label)
                        .role(Role::RadioButton)
                        .aria_selected(is_chosen)
                        .selected(is_chosen)
                        .h(design.part(Part::Control))
                        .px(design.space(Space::Medium))
                        .text_size(design.text(TextSize::Body))
                        .font_weight(FontWeight::NORMAL)
                        .rounded_none()
                        // As pontas seguem o canto do grupo, um pixel por dentro da borda.
                        .when(index == 0, |this| this.rounded_l(corner - BORDER))
                        .when(index == last, |this| this.rounded_r(corner - BORDER))
                        .when(is_chosen, |this| {
                            this.bg(colors.text).text_color(colors.background)
                        })
                        .on_click(move |_, window, cx| {
                            if !is_chosen {
                                choose(value, window, cx);
                            }
                        })
                }),
        )
}

const BORDER: gpui_kit::Pixels = gpui_kit::px(1.);
