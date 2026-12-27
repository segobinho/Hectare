//! Colunas da lista e a largura de cada uma.

use gpui_kit::{Pixels, SharedString};
use hectare_design::{Design, Space};
use rust_i18n::t;

/// Uma coluna da lista.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ChangeColumn {
    Item,
    File,
    Folder,
    Bar,
    Change,
    Before,
    After,
    Difference,
}

/// Quais colunas a lista tem.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Layout {
    /// O que há em uma pasta.
    #[default]
    Folders,
    /// Arquivos de várias pastas.
    Files,
}

impl Layout {
    /// Da esquerda para a direita.
    const fn columns(self) -> &'static [ChangeColumn] {
        match self {
            Self::Folders => &[
                ChangeColumn::Item,
                ChangeColumn::Bar,
                ChangeColumn::Before,
                ChangeColumn::After,
                ChangeColumn::Difference,
            ],
            Self::Files => &[
                ChangeColumn::File,
                ChangeColumn::Folder,
                ChangeColumn::Change,
                ChangeColumn::Before,
                ChangeColumn::After,
                ChangeColumn::Difference,
            ],
        }
    }
}

impl ChangeColumn {
    /// `is_now` diz se a leitura nova é o que há no disco.
    pub(super) fn title(self, is_now: bool) -> SharedString {
        match self {
            Self::File => t!("column.file"),
            Self::Item | Self::Folder => t!("column.folder"),
            Self::Bar => t!("column.change"),
            Self::Change => t!("column.happened"),
            Self::Before => t!("column.before"),
            Self::After if is_now => t!("column.now"),
            Self::After => t!("column.after"),
            Self::Difference => t!("column.difference"),
        }
        .into()
    }

    /// Números ficam à direita, para as casas se alinharem.
    pub(super) const fn is_number(self) -> bool {
        matches!(self, Self::Before | Self::After | Self::Difference)
    }

    /// Algarismos que cabem nas colunas que não crescem.
    const fn digits(self) -> Option<u16> {
        match self {
            Self::Item | Self::File | Self::Folder | Self::Bar => None,
            Self::Change | Self::Difference => Some(13),
            Self::Before | Self::After => Some(12),
        }
    }
}

/// Colunas de `layout` com a largura de cada uma. As duas primeiras dividem o
/// que sobra.
pub(super) fn fit(
    layout: Layout,
    available: Pixels,
    design: &Design,
) -> Vec<(ChangeColumn, Pixels)> {
    let fixed = |column: ChangeColumn| {
        let digits = column.digits()?;
        Some(design.digits(digits) + design.space(Space::Small))
    };
    let columns = layout.columns();
    let used = columns.iter().filter_map(|column| fixed(*column));
    let left = (available - used.fold(Pixels::ZERO, |sum, width| sum + width)).max(Pixels::ZERO);
    let first = (left / 2.).round();
    let width = |column| match column {
        ChangeColumn::Item | ChangeColumn::File => first,
        _ => fixed(column).unwrap_or(left - first),
    };
    columns
        .iter()
        .map(|&column| (column, width(column)))
        .collect()
}
