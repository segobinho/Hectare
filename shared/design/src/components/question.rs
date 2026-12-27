use crate::{ActiveDesign as _, Corner, Part, Space, TextSize};
use gpui_kit::{App, Styled as _, component::dialog::Dialog};

/// A aparência de uma pergunta sobre a tela. O título, o texto e os botões são
/// de quem pergunta.
pub fn question_dialog(dialog: Dialog, cx: &App) -> Dialog {
    let design = cx.design();
    dialog
        .centered()
        .close_button(false)
        .width(design.part(Part::Dialog))
        .p(design.space(Space::Page))
        .rounded(design.corner(Corner::Large))
        .bg(design.colors.background)
        .border_color(design.colors.border)
        .text_size(design.text(TextSize::Page))
}
