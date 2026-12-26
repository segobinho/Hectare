use crate::{ActiveDesign as _, Corner, Part};
use gpui_kit::{App, Div, Hsla, Styled as _, div, prelude::FluentBuilder as _};

/// Amostra de cor ao lado de um nome. Com `outline`, leva um contorno.
pub fn sample(fill: Hsla, outline: Option<Hsla>, cx: &App) -> Div {
    let design = cx.design();
    div()
        .flex_shrink_0()
        .size(design.part(Part::Sample))
        .rounded(design.corner(Corner::Small))
        .bg(fill)
        .when_some(outline, |this, color| this.border_1().border_color(color))
}
