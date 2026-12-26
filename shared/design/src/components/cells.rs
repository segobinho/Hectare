use crate::{ActiveDesign as _, Part, Space};
use gpui_kit::{App, Edges, Pixels, component::Size};

/// Espaço em volta do conteúdo de uma célula, em uma tabela de `count` colunas.
/// As pontas ficam alinhadas com a barra do topo e o rodapé.
#[must_use]
pub fn cell_paddings(column: usize, count: usize, cx: &App) -> Edges<Pixels> {
    let design = cx.design();
    // Abaixo do valor da tabela pronta, o título sairia do alinhamento.
    let least = Size::Size(design.part(Part::Row))
        .table_cell_padding()
        .right;
    let inner = design.space(Space::Small).max(least);
    let outer = design.space(Space::Medium).max(least);
    Edges {
        left: if column == 0 { outer } else { Pixels::ZERO },
        right: if column + 1 == count { outer } else { inner },
        ..Edges::default()
    }
}
