use crate::{ActiveDesign as _, Corner, Part, Space};
use gpui_kit::{
    AnyElement, App, Div, FontWeight, Hsla, IntoElement, ParentElement as _, SharedString,
    Styled as _,
    assets::IconName,
    component::{Icon, h_flex, v_flex},
    div,
};

/// Importância de um aviso.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Só informa.
    Neutral,
    /// Deu certo.
    Success,
    /// Pede atenção.
    Warning,
    /// Algo falhou.
    Danger,
}

impl Tone {
    fn color(self, cx: &App) -> Hsla {
        let colors = cx.design().colors;
        match self {
            Self::Neutral => colors.border,
            Self::Success => colors.success,
            Self::Warning => colors.warning,
            Self::Danger => colors.danger,
        }
    }
}

/// Faixa entre as abas e o conteúdo, com uma ação à direita.
pub fn notice_band(
    tone: Tone,
    icon: IconName,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    action: impl IntoElement,
    cx: &App,
) -> Div {
    let design = cx.design();
    tinted(tone, cx)
        .border_b_1()
        .items_center()
        .px(design.space(Space::Medium))
        .py(design.space(Space::Small))
        .child(mark(tone, icon, cx))
        .child(
            // O título e a explicação dividem a linha e quebram juntos.
            h_flex()
                .flex_1()
                .min_w_0()
                .flex_wrap()
                .gap_x(design.space(Space::Small) / 2.)
                .child(strong(title))
                .child(div().child(detail.into())),
        )
        .child(action)
}

/// Bloco dentro de uma página.
pub fn notice_block(
    tone: Tone,
    icon: IconName,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    cx: &App,
) -> Div {
    let design = cx.design();
    tinted(tone, cx)
        .border_1()
        .rounded(design.corner(Corner::Control))
        .items_start()
        .p(design.space(Space::Medium))
        .child(mark(tone, icon, cx))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(design.space(Space::Hair))
                .child(strong(title))
                .child(div().child(detail.into())),
        )
}

fn tinted(tone: Tone, cx: &App) -> Div {
    let design = cx.design();
    let color = tone.color(cx);
    div()
        .flex()
        .w_full()
        .gap(design.space(Space::Medium))
        .bg(color.opacity(0.14))
        .border_color(color)
}

fn mark(tone: Tone, icon: IconName, cx: &App) -> AnyElement {
    Icon::new(icon)
        .size(cx.design().part(Part::Icon))
        .flex_shrink_0()
        .text_color(tone.color(cx))
        .into_any_element()
}

fn strong(text: impl Into<SharedString>) -> Div {
    div().font_weight(FontWeight::SEMIBOLD).child(text.into())
}
