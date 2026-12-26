//! Colunas da tabela e a largura de cada uma.

use gpui_kit::{Pixels, SharedString};
use hectare_core::SortKey;
use hectare_design::{Design, Space};
use rust_i18n::t;

/// Uma coluna da tabela.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileColumn {
    Name,
    Bar,
    Size,
    Share,
    Items,
    Modified,
}

/// Da esquerda para a direita.
const ALL: [FileColumn; 6] = [
    FileColumn::Name,
    FileColumn::Bar,
    FileColumn::Size,
    FileColumn::Share,
    FileColumn::Items,
    FileColumn::Modified,
];

/// As que saem quando falta espaço, na ordem em que saem. O nome e o tamanho
/// ficam sempre.
const OPTIONAL: [FileColumn; 4] = [
    FileColumn::Modified,
    FileColumn::Items,
    FileColumn::Bar,
    FileColumn::Share,
];

/// Menor largura da coluna do nome, em algarismos.
const NAME: u16 = 16;

impl FileColumn {
    pub fn title(self) -> SharedString {
        match self {
            Self::Name => t!("column.name").into(),
            Self::Bar => SharedString::default(),
            Self::Size => t!("column.size").into(),
            Self::Share => t!("column.share").into(),
            Self::Items => t!("column.items").into(),
            Self::Modified => t!("column.modified").into(),
        }
    }

    pub const fn sort_key(self) -> Option<SortKey> {
        match self {
            Self::Name => Some(SortKey::Name),
            Self::Size => Some(SortKey::Disk),
            Self::Items => Some(SortKey::Items),
            Self::Modified => Some(SortKey::Modified),
            // A porcentagem tem a mesma ordem do tamanho.
            Self::Bar | Self::Share => None,
        }
    }

    /// Largura das colunas que não crescem.
    fn width(self, design: &Design) -> Pixels {
        // Cabem o maior valor e o título, nos dois idiomas.
        let digits = match self {
            Self::Name => NAME,
            Self::Bar => 8,
            Self::Size | Self::Items => 10,
            Self::Share => 6,
            Self::Modified => 12,
        };
        design.digits(digits) + design.space(Space::Small)
    }
}

/// Colunas que cabem em `available`, com a largura de cada uma. A do nome fica
/// com o que sobra.
pub(crate) fn fit(available: Pixels, design: &Design) -> Vec<(FileColumn, Pixels)> {
    let mut columns = ALL.map(|column| (column, column.width(design))).to_vec();
    let used = |columns: &[(FileColumn, Pixels)]| {
        columns
            .iter()
            .fold(Pixels::ZERO, |sum, (_, width)| sum + *width)
    };
    for optional in OPTIONAL {
        if used(&columns) <= available {
            break;
        }
        columns.retain(|(column, _)| *column != optional);
    }
    let left = available - used(&columns);
    columns[0].1 += left.max(Pixels::ZERO);
    columns
}
