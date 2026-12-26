use crate::{ActiveDesign as _, Corner, Part};
use gpui_kit::{App, Div, Hsla, ParentElement as _, Styled as _, div, relative};

/// Barra de proporção, de 0 (vazia) a 1 (cheia).
pub fn meter(fraction: f32, track: Hsla, fill: Hsla, cx: &App) -> Div {
    let design = cx.design();
    let corner = design.corner(Corner::Small);
    div()
        .w_full()
        .h(design.part(Part::Meter))
        .rounded(corner)
        .bg(track)
        .child(
            div()
                .h_full()
                .w(relative(fraction.clamp(0., 1.)))
                .rounded(corner)
                .bg(fill),
        )
}
