use gpui_kit::{Div, ParentElement as _, SharedString, Styled as _, div};

/// Caminho em uma linha. Se não couber, perde o meio: o começo diz o disco, e o
/// fim diz qual é a pasta.
pub fn path_text(path: impl Into<SharedString>) -> Div {
    div()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis_middle()
        .child(path.into())
}
