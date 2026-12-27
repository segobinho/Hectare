use crate::{ActiveDesign as _, Corner, Part, Space, TextSize};
use gpui_kit::{
    App, ElementId, FontWeight, SharedString, Styled as _,
    assets::IconName,
    component::{
        Icon,
        button::{Button, ButtonCustomVariant, ButtonVariants as _},
    },
};

/// Botão comum, só com a borda.
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Button {
    let design = cx.design();
    Button::new(id)
        .label(label)
        .h(design.part(Part::Control))
        .px(design.space(Space::Medium))
        .rounded(design.corner(Corner::Control))
        .text_size(design.text(TextSize::Body))
        .font_weight(FontWeight::MEDIUM)
}

/// Botão da ação principal. Só um por tela.
pub fn primary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    cx: &App,
) -> Button {
    button(id, label, cx).primary()
}

/// Botão que apaga algo. Só aparece na tela de limpeza.
pub fn danger_button(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Button {
    button(id, label, cx).danger()
}

/// Aparência de um botão na barra do topo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarButton {
    /// Com borda.
    Outlined,
    /// Só o texto ou o ícone.
    Plain,
}

/// Botão da barra do topo só com um ícone. `label` é lido pelos leitores de tela.
pub fn bar_icon_button(
    id: impl Into<ElementId>,
    icon: IconName,
    label: impl Into<SharedString>,
    cx: &App,
) -> Button {
    bar_button(id, BarButton::Plain, cx)
        .icon(Icon::new(icon))
        .accessibility_label(label)
        // Sem texto, o botão pronto já tem largura fixa, e a folga espremeria o ícone.
        .px_0()
        .flex_shrink_0()
}

/// Botão da barra do topo, que tem cores próprias.
pub fn bar_button(id: impl Into<ElementId>, kind: BarButton, cx: &App) -> Button {
    let design = cx.design();
    let colors = design.colors;
    let look = ButtonCustomVariant::new(cx)
        .foreground(colors.bar_text)
        .hover(colors.bar_text.opacity(0.1))
        .active(colors.bar_text.opacity(0.2));
    Button::new(id)
        .custom(look)
        .h(design.part(Part::Control))
        .px(design.space(match kind {
            BarButton::Outlined => Space::Medium,
            BarButton::Plain => Space::Small,
        }))
        .rounded(design.corner(Corner::Control))
        .text_size(design.text(TextSize::Body))
        .font_weight(FontWeight::MEDIUM)
        .border_1()
        .border_color(match kind {
            BarButton::Outlined => colors.bar_border,
            BarButton::Plain => colors.bar_border.opacity(0.),
        })
}
