//! Cores dos gráficos.
//!
//! [`tones`] diz o que a cor de cada forma significa, e [`Palette`] escolhe a
//! cor. Assim, um tema novo não muda o cálculo.

use crate::{Chart, FileKind, Key};
use hectare_core::{EntryKind, NodeId, Timestamp, Tree};
use std::collections::HashMap;

#[cfg(test)]
mod tests;

/// O que a cor representa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorBy {
    /// Tipo de arquivo. Uma pasta recebe o que mais ocupa espaço dentro dela.
    Kind,
    /// Tempo desde a última mudança. Uma pasta recebe a do item mais recente.
    Age {
        /// Momento atual.
        now: Timestamp,
    },
    /// Níveis abaixo da pasta escolhida.
    Depth,
}

/// Significado da cor de uma forma.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tone {
    /// Tipo de arquivo.
    Kind(FileKind),
    /// Tempo desde a última mudança.
    Age(Age),
    /// Item sem data.
    Undated,
    /// Níveis abaixo da pasta escolhida.
    Depth(u16),
    /// Soma de itens pequenos.
    Smaller,
}

/// Faixa de tempo desde a última mudança.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Age {
    /// Até 30 dias, ou com data no futuro.
    Month,
    /// Até 182 dias.
    HalfYear,
    /// Até 365 dias.
    Year,
    /// Até 1.095 dias.
    ThreeYears,
    /// Mais que isso.
    Older,
}

impl Age {
    /// Todas as faixas, da mais recente para a mais antiga.
    pub const ALL: [Self; 5] = [
        Self::Month,
        Self::HalfYear,
        Self::Year,
        Self::ThreeYears,
        Self::Older,
    ];

    /// Faixa de um item modificado em `modified`.
    #[must_use]
    pub fn at(now: Timestamp, modified: Timestamp) -> Self {
        const DAY: i64 = 24 * 60 * 60;
        let seconds = now.unix() - modified.unix();
        match seconds {
            _ if seconds <= 30 * DAY => Self::Month,
            _ if seconds <= 182 * DAY => Self::HalfYear,
            _ if seconds <= 365 * DAY => Self::Year,
            _ if seconds <= 1_095 * DAY => Self::ThreeYears,
            _ => Self::Older,
        }
    }
}

/// Significado da cor de cada forma, na ordem de [`Chart::cells`].
///
/// Por tipo de arquivo, percorre tudo que está dentro da pasta escolhida.
#[must_use]
pub fn tones<S>(tree: &Tree, chart: &Chart<S>, by: ColorBy) -> Vec<Tone> {
    let dominant = match by {
        ColorBy::Kind => dominant_kinds(tree, chart),
        ColorBy::Age { .. } | ColorBy::Depth => Vec::new(),
    };
    let cells = chart.cells().iter().enumerate();
    cells
        .map(|(index, cell)| {
            let entry = match cell.key {
                Key::Item(id) => tree.get(id),
                Key::Smaller(_) => None,
            };
            let Some(entry) = entry else {
                return Tone::Smaller;
            };
            match by {
                ColorBy::Kind if entry.kind() == EntryKind::Dir => Tone::Kind(dominant[index]),
                ColorBy::Kind => Tone::Kind(FileKind::of(&entry)),
                ColorBy::Age { now } => entry
                    .modified()
                    .map_or(Tone::Undated, |modified| Tone::Age(Age::at(now, modified))),
                ColorBy::Depth => Tone::Depth(cell.depth),
            }
        })
        .collect()
}

/// Bytes de cada tipo, na ordem de [`FileKind::ALL`].
type KindSizes = [u64; FileKind::ALL.len()];

/// Tipo que mais ocupa espaço em cada forma.
///
/// Passa uma vez por cada item. O tamanho vai para a forma mais interna que o
/// contém, e no fim cada uma soma o próprio conteúdo.
fn dominant_kinds<S>(tree: &Tree, chart: &Chart<S>) -> Vec<FileKind> {
    let cells = chart.cells();
    let mut shown: HashMap<NodeId, usize> = HashMap::with_capacity(cells.len());
    for (index, cell) in cells.iter().enumerate() {
        if let Key::Item(id) = cell.key {
            shown.insert(id, index);
        }
    }
    // O tipo é decidido uma vez por extensão. Por arquivo, levaria o dobro do
    // tempo.
    let kinds: Vec<_> = tree.extensions().map(FileKind::of_extension).collect();
    let mut sizes = vec![KindSizes::default(); cells.len()];
    let mut pending: Vec<_> = match cells.first().map(|cell| cell.key) {
        Some(Key::Item(root)) => vec![(root, 0)],
        _ => Vec::new(),
    };
    while let Some((folder, index)) = pending.pop() {
        let open = cells[index].is_open();
        for entry in tree.children(folder) {
            if entry.kind() == EntryKind::Dir {
                // Em uma pasta fechada, nenhum item tem forma própria.
                let inside = if open { shown.get(&entry.id()) } else { None };
                pending.push((entry.id(), inside.copied().unwrap_or(index)));
            } else {
                let kind = kinds[entry.extension_id().index()];
                sizes[index][kind as usize] += chart.measure().of(&entry);
            }
        }
    }
    // Uma pasta vem sempre antes do conteúdo dela.
    for index in (0..cells.len()).rev() {
        for child in cells[index].child_range() {
            let inside = sizes[child];
            for (total, size) in sizes[index].iter_mut().zip(inside) {
                *total += size;
            }
        }
    }
    sizes.iter().map(largest).collect()
}

/// Em um empate, vale o primeiro da legenda.
fn largest(sizes: &KindSizes) -> FileKind {
    let mut best = FileKind::Other;
    for kind in FileKind::ALL.into_iter().rev() {
        if sizes[kind as usize] >= sizes[best as usize] && sizes[kind as usize] > 0 {
            best = kind;
        }
    }
    best
}

/// Uma cor em sRGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgb(pub u8, pub u8, pub u8);

/// Cor de cada significado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Palette {
    /// Tipos de arquivo, na ordem de [`FileKind::ALL`].
    pub kinds: [Rgb; FileKind::ALL.len()],
    /// Idades, na ordem de [`Age::ALL`].
    pub ages: [Rgb; Age::ALL.len()],
    /// Níveis, a partir da pasta escolhida. Os mais fundos usam a última cor.
    pub depths: [Rgb; 7],
    /// Itens sem data.
    pub undated: Rgb,
    /// Soma de itens pequenos.
    pub smaller: Rgb,
}

impl Palette {
    /// Cores para fundo escuro, provisórias até a Etapa 8.
    ///
    /// Qualquer tipo pode ficar ao lado de qualquer outro. Por isso, todos os
    /// pares foram escolhidos para continuar diferentes nas três formas de
    /// daltonismo.
    pub const DARK: Self = Self {
        kinds: [
            Rgb(0x23, 0x65, 0xD1),
            Rgb(0x43, 0xD5, 0xDC),
            Rgb(0xC4, 0x7D, 0xF4),
            Rgb(0xC3, 0xE1, 0x43),
            Rgb(0xF1, 0xAA, 0x92),
            Rgb(0xBB, 0x2C, 0x54),
            Rgb(0x52, 0xB2, 0x3B),
            Rgb(0x8A, 0x8A, 0x8A),
        ],
        ages: [
            Rgb(0x0F, 0x4A, 0x96),
            Rgb(0x1B, 0x64, 0xBE),
            Rgb(0x25, 0x7D, 0xE0),
            Rgb(0x6A, 0xAB, 0xF1),
            Rgb(0xB6, 0xD5, 0xF8),
        ],
        depths: [
            Rgb(0x0E, 0x3D, 0x7E),
            Rgb(0x17, 0x57, 0xAC),
            Rgb(0x23, 0x70, 0xCD),
            Rgb(0x33, 0x8C, 0xED),
            Rgb(0x6A, 0xAB, 0xF1),
            Rgb(0x9D, 0xC8, 0xF7),
            Rgb(0xCC, 0xE3, 0xFD),
        ],
        undated: Rgb(0x8A, 0x8A, 0x8A),
        smaller: Rgb(0x5A, 0x5A, 0x5A),
    };

    /// Cor de um significado.
    #[must_use]
    pub fn color(&self, tone: Tone) -> Rgb {
        match tone {
            Tone::Kind(kind) => self.kinds[kind as usize],
            Tone::Age(age) => self.ages[age as usize],
            Tone::Undated => self.undated,
            Tone::Depth(depth) => self.depths[usize::from(depth).min(self.depths.len() - 1)],
            Tone::Smaller => self.smaller,
        }
    }
}
