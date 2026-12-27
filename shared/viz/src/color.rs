//! Cores dos gráficos.
//!
//! [`tones`] diz o que a cor de cada forma significa. Quem escolhe a cor é o
//! tema em uso, na tela. Assim, um tema novo não muda o cálculo.

use crate::{Chart, Key};
use hectare_core::{Age, EntryKind, FileKind, NodeId, Timestamp, Tree};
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
    /// Entre duas datas, novo ou maior.
    Grew,
    /// Entre duas datas, menor.
    Shrank,
    /// Entre duas datas, do mesmo tamanho.
    Same,
    /// Não dá para saber o que mudou.
    Unknown,
}

/// Significado da cor de cada forma pelo que mudou entre duas datas.
///
/// `difference` diz quantos bytes um item ganhou ou perdeu, ou `None` se não dá
/// para saber.
#[must_use]
pub fn change_tones<S>(chart: &Chart<S>, difference: impl Fn(NodeId) -> Option<i64>) -> Vec<Tone> {
    let tone = |key| match key {
        Key::Smaller(_) => Tone::Smaller,
        Key::Item(id) => match difference(id) {
            None => Tone::Unknown,
            Some(0) => Tone::Same,
            Some(1..) => Tone::Grew,
            Some(_) => Tone::Shrank,
        },
    };
    chart.cells().iter().map(|cell| tone(cell.key)).collect()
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
