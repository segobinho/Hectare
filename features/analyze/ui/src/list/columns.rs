//! Colunas da lista e a largura de cada uma.

use gpui_kit::{Pixels, SharedString};
use hectare_design::{Design, Space};
use rust_i18n::t;

/// Uma coluna da lista.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FileColumn {
    Rank,
    Name,
    Folder,
    Bar,
    Size,
    Share,
    Modified,
}

/// Quais colunas a lista tem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Layout {
    /// Resultados de uma busca.
    Results,
    /// Os maiores, com a posição e a parte do total.
    Ranking,
}

impl Layout {
    /// Da esquerda para a direita.
    const fn columns(self) -> &'static [FileColumn] {
        match self {
            Self::Results => &[
                FileColumn::Name,
                FileColumn::Folder,
                FileColumn::Size,
                FileColumn::Modified,
            ],
            Self::Ranking => &[
                FileColumn::Rank,
                FileColumn::Name,
                FileColumn::Folder,
                FileColumn::Bar,
                FileColumn::Size,
                FileColumn::Share,
            ],
        }
    }
}

/// Parte do espaço livre que fica com o nome. O resto é da pasta.
const NAME: f32 = 0.57;

impl FileColumn {
    pub(super) fn title(self) -> SharedString {
        match self {
            Self::Rank | Self::Bar => SharedString::default(),
            Self::Name => t!("column.name").into(),
            Self::Folder => t!("column.folder").into(),
            Self::Size => t!("column.size").into(),
            Self::Share => t!("column.share").into(),
            Self::Modified => t!("column.modified").into(),
        }
    }

    /// Números ficam à direita, para as casas se alinharem.
    pub(super) const fn is_number(self) -> bool {
        matches!(self, Self::Size | Self::Share | Self::Modified)
    }

    /// Algarismos que cabem nas colunas que não crescem.
    const fn digits(self) -> Option<u16> {
        match self {
            Self::Name | Self::Folder => None,
            Self::Rank => Some(5),
            Self::Bar => Some(14),
            Self::Size => Some(12),
            Self::Share => Some(6),
            Self::Modified => Some(13),
        }
    }
}

/// Colunas de `layout` com a largura de cada uma. O nome e a pasta dividem o
/// que sobra.
pub(super) fn fit(layout: Layout, available: Pixels, design: &Design) -> Vec<(FileColumn, Pixels)> {
    let fixed = |column: FileColumn| {
        let digits = column.digits()?;
        Some(design.digits(digits) + design.space(Space::Small))
    };
    let columns = layout.columns();
    let used = columns.iter().filter_map(|column| fixed(*column));
    let left = (available - used.fold(Pixels::ZERO, |sum, width| sum + width)).max(Pixels::ZERO);
    let name = (left * NAME).round();
    let width = |column| match column {
        FileColumn::Name => name,
        _ => fixed(column).unwrap_or(left - name),
    };
    columns
        .iter()
        .map(|&column| (column, width(column)))
        .collect()
}
