//! Faixa com o espaço do disco, acima do gráfico.

use gpui_kit::{
    App, Div, FontWeight, Hsla, ParentElement as _, SharedString, Styled as _,
    component::{h_flex, v_flex},
    div, relative,
};
use hectare_core::ByteSize;
use hectare_design::{ActiveDesign as _, Corner, Part, Space, TextSize};
use hectare_session::{Content, DiskSpace, Session};
use rust_i18n::t;

#[cfg(test)]
mod tests;

/// Em que o espaço do disco está sendo usado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Parts {
    files: ByteSize,
    /// Usado, mas fora dos arquivos lidos.
    unknown: ByteSize,
    free: ByteSize,
}

impl Parts {
    /// Os arquivos podem somar mais que o espaço usado, porque o disco muda
    /// durante a leitura. Nesse caso, nada fica sem identificação.
    fn new(files: ByteSize, disk: DiskSpace) -> Self {
        let used = disk.total.bytes().saturating_sub(disk.free.bytes());
        Self {
            files,
            unknown: ByteSize::new(used.saturating_sub(files.bytes())),
            free: disk.free,
        }
    }
}

/// Desenha a faixa. Só existe na raiz de um disco: em outra pasta, os números
/// não seriam os dela.
pub(crate) fn disk_strip(session: &Session, cx: &App) -> Option<Div> {
    let disk = session.disk()?;
    if !session.folder().is_root() || disk.total == ByteSize::ZERO {
        return None;
    }
    let files = match session.content() {
        Content::Empty => return None,
        Content::Ready(tree) => tree.root().disk(),
        Content::Live(preview) => {
            let mut folders = preview.folders.iter();
            folders.find(|folder| folder.path.is_root())?.disk
        }
    };
    let parts = Parts::new(files, disk);
    let is_live = matches!(session.content(), Content::Live(_));
    let design = cx.design();
    let colors = design.colors;
    let language = design.look.language;
    // Durante a leitura, o que falta ler ainda vai ser identificado.
    let unknown = if is_live {
        t!("disk.unread")
    } else {
        t!("disk.unknown")
    };
    let entries: [(SharedString, ByteSize, Hsla); 3] = [
        (t!("disk.files").into(), parts.files, colors.text),
        (unknown.into(), parts.unknown, colors.border),
        (t!("disk.free").into(), parts.free, colors.divider),
    ];
    let height = design.part(Part::Meter);
    let sum = entries.iter().map(|entry| entry.1.bytes() as f64).sum();
    let bar = h_flex()
        .w_full()
        .h(height)
        .gap(design.space(Space::Hair))
        .overflow_hidden()
        .rounded(height / 2.)
        .children(entries.iter().filter_map(|(_, size, color)| {
            let share = share(*size, sum)?;
            Some(div().h_full().flex_basis(relative(share)).bg(*color))
        }));
    let legend = h_flex()
        .w_full()
        .flex_wrap()
        .gap_x(design.space(Space::Medium))
        .text_size(design.text(TextSize::Small))
        .text_color(colors.muted)
        .children(entries.map(|(name, size, color)| {
            h_flex()
                .gap(design.space(Space::Small) / 1.5)
                .child(
                    div()
                        .size(design.part(Part::Sample))
                        .rounded(design.corner(Corner::Small))
                        .bg(color),
                )
                .child(name)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text)
                        .child(language.size(size)),
                )
        }))
        .child(div().flex_1())
        .child(t!("disk.total", size = language.size(disk.total)).into_owned());
    Some(
        v_flex()
            .flex_shrink_0()
            .gap(design.space(Space::Small))
            .child(bar)
            .child(legend),
    )
}

/// Parte da barra, de 0 a 1. O que é zero não aparece, nem como um risco.
fn share(size: ByteSize, sum: f64) -> Option<f32> {
    (size > ByteSize::ZERO).then(|| (size.bytes() as f64 / sum) as f32)
}
