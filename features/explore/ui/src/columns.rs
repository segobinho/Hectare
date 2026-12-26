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

/// Da esquerda para a direita. As últimas são as primeiras a sair quando falta
/// espaço.
const ALL: [FileColumn; 6] = [
    FileColumn::Name,
    FileColumn::Bar,
    FileColumn::Size,
    FileColumn::Share,
    FileColumn::Items,
    FileColumn::Modified,
];

/// Estas ficam sempre. O nome precisa delas para fazer sentido.
const ALWAYS: usize = 4;

/// Menor largura da coluna do nome, em algarismos.
const NAME: u16 = 24;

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
            Self::Bar | Self::Size | Self::Items => 10,
            Self::Share => 7,
            Self::Modified => 12,
        };
        design.digits(digits) + design.space(Space::Small)
    }
}

/// Colunas que cabem em `available`, com a largura de cada uma. A do nome fica
/// com o que sobra.
pub(crate) fn fit(available: Pixels, design: &Design) -> Vec<(FileColumn, Pixels)> {
    let widths = ALL.map(|column| (column, column.width(design)));
    let mut count = ALL.len();
    let mut used = widths
        .iter()
        .fold(Pixels::ZERO, |sum, (_, width)| sum + *width);
    while count > ALWAYS && used > available {
        count -= 1;
        used -= widths[count].1;
    }
    let mut columns = widths[..count].to_vec();
    columns[0].1 += (available - used).max(Pixels::ZERO);
    columns
}
