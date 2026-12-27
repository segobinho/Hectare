//! O que os dois gráficos têm em comum: quais pastas abrir e até onde.

use crate::group::group;
use hectare_core::{ByteSize, Entry, EntryKind, NodeId, Tree};
use std::{cmp::Reverse, collections::BinaryHeap, ops::Range};

/// Tamanho que o gráfico representa.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Measure {
    /// Espaço ocupado no disco.
    #[default]
    Disk,
    /// Tamanho do conteúdo.
    Logical,
}

impl Measure {
    pub(crate) fn of(self, entry: &Entry<'_>) -> u64 {
        match self {
            Self::Disk => entry.disk(),
            Self::Logical => entry.logical(),
        }
        .bytes()
    }
}

/// A que parte da árvore uma forma pertence.
///
/// Não muda quando o gráfico é refeito, por exemplo com outro tamanho de
/// janela. Serve para ligar a forma antiga à nova em uma animação.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// Um item.
    Item(NodeId),
    /// A soma dos itens desta pasta que não aparecem sozinhos.
    Smaller(NodeId),
}

/// Uma forma do gráfico.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell<S> {
    /// O que ela representa.
    pub key: Key,
    /// Onde ela fica.
    pub shape: S,
    /// Tamanho representado.
    pub size: ByteSize,
    /// Quantos itens a forma junta. É 1 em [`Key::Item`].
    pub count: u32,
    /// Níveis abaixo da pasta escolhida, que tem zero.
    pub depth: u16,
    /// Parte do total que decidiu a forma, de 0 a 1.
    pub(crate) share: f64,
    children: Range<u32>,
}

impl<S> Cell<S> {
    /// Indica se o conteúdo desta pasta aparece no gráfico.
    #[must_use]
    pub fn is_open(&self) -> bool {
        !self.children.is_empty()
    }

    pub(crate) fn child_range(&self) -> Range<usize> {
        self.children.start as usize..self.children.end as usize
    }
}

/// Um gráfico pronto para pintar.
#[derive(Clone, Debug, PartialEq)]
pub struct Chart<S> {
    pub(crate) cells: Vec<Cell<S>>,
    pub(crate) measure: Measure,
}

impl<S> Chart<S> {
    /// Todas as formas, em ordem de pintura. A primeira é a pasta escolhida.
    #[must_use]
    pub fn cells(&self) -> &[Cell<S>] {
        &self.cells
    }

    /// O que aparece dentro de uma pasta deste gráfico.
    #[must_use]
    pub fn children(&self, cell: &Cell<S>) -> &[Cell<S>] {
        self.cells.get(cell.child_range()).unwrap_or_default()
    }

    /// Tamanho que o gráfico representa.
    #[must_use]
    pub const fn measure(&self) -> Measure {
        self.measure
    }
}

/// Quanto `size` é de `whole`, de 0 a 1.
pub(crate) fn part(size: u64, whole: u64) -> f64 {
    size as f64 / whole.max(1) as f64
}

/// Regras de um tipo de gráfico.
pub(crate) trait Layout {
    type Shape: Copy;

    /// Indica se a soma dos menores fica no fim, e não na ordem de tamanho.
    const SMALLER_LAST: bool;

    /// Prepara uma pasta para receber o conteúdo.
    ///
    /// Devolve a menor parte dela, de 0 a 1, que ainda daria para ver, ou
    /// `None` se não houver espaço.
    fn open(&self, folder: &mut Self::Shape, depth: u16) -> Option<f64>;

    /// Divide a pasta entre `sizes`. Chama `put` uma vez para cada um, em ordem.
    fn place(&self, folder: &Self::Shape, sizes: &[u64], put: impl FnMut(Self::Shape));
}

/// Monta um gráfico de `folder`, com até `limit` formas.
///
/// As maiores pastas abrem primeiro. Assim, quando o limite acaba, só as
/// menores ficam fechadas. Devolve `None` se o item não existir.
pub(crate) fn build<L: Layout>(
    tree: &Tree,
    folder: NodeId,
    measure: Measure,
    limit: usize,
    shape: L::Shape,
    layout: &L,
) -> Option<Chart<L::Shape>> {
    let root = tree.get(folder)?;
    let whole = measure.of(&root);
    let mut cells = vec![Cell {
        key: Key::Item(folder),
        shape,
        size: ByteSize::new(whole),
        count: 1,
        depth: 0,
        share: 1.,
        children: 0..0,
    }];
    let mut pending = BinaryHeap::from([(whole, Reverse(0), folder)]);
    let mut sizes = Vec::new();
    while let Some((total, Reverse(index), folder)) = pending.pop() {
        // Uma pasta só com a soma dos menores não diz nada, por isso são dois.
        let room = limit.saturating_sub(cells.len());
        if room < 2 {
            break;
        }
        let Cell {
            mut shape, depth, ..
        } = cells[index];
        let Some(share) = layout.open(&mut shape, depth) else {
            continue;
        };
        let group = group(tree, folder, measure, share * total as f64, room);
        // A pasta escolhida sempre abre, para o gráfico não ficar vazio.
        if group.visible.is_empty() && (index > 0 || group.hidden == 0) {
            continue;
        }

        let first = cells.len();
        let mut add = |key, size, count| {
            sizes.push(size);
            cells.push(Cell {
                key,
                shape,
                size: ByteSize::new(size),
                count,
                depth: depth.saturating_add(1),
                share: part(size, whole),
                children: 0..0,
            });
        };
        let mut smaller = (group.hidden > 0).then_some(group.smaller);
        for entry in &group.visible {
            let size = measure.of(entry);
            if !L::SMALLER_LAST
                && let Some(sum) = smaller.take_if(|sum| *sum > size)
            {
                add(Key::Smaller(folder), sum, group.hidden);
            }
            add(Key::Item(entry.id()), size, 1);
        }
        if let Some(sum) = smaller {
            add(Key::Smaller(folder), sum, group.hidden);
        }

        let mut next = first;
        layout.place(&shape, &sizes, |shape| {
            cells[next].shape = shape;
            next += 1;
        });
        debug_assert_eq!(next, cells.len());
        sizes.clear();
        cells[index].shape = shape;
        cells[index].children = first as u32..cells.len() as u32;
        for (index, cell) in cells.iter().enumerate().skip(first) {
            if let Key::Item(id) = cell.key
                && tree
                    .get(id)
                    .is_some_and(|item| item.kind() == EntryKind::Dir)
            {
                pending.push((cell.size.bytes(), Reverse(index), id));
            }
        }
    }
    Some(Chart { cells, measure })
}
