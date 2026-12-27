//! Treemap: retângulos com área proporcional ao tamanho.
//!
//! O arranjo é o "squarified", de Bruls, Huizing e van Wijk (2000), que mantém
//! os retângulos perto do quadrado.

use crate::{
    Chart, Measure, Rect,
    chart::{Layout, build},
};
use hectare_core::{NodeId, Tree};

#[cfg(test)]
mod tests;

/// Área mínima de um item, em pixels: um quadrado de 3 por 3.
const MIN_AREA: f64 = 9.0;

/// Escolhas do treemap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TreemapOptions {
    /// Tamanho representado.
    pub measure: Measure,
    /// Margem entre uma pasta e o conteúdo dela.
    pub padding: f32,
    /// Altura da faixa com o nome da pasta.
    pub header: f32,
    /// Máximo de retângulos.
    pub limit: usize,
}

impl Default for TreemapOptions {
    fn default() -> Self {
        Self {
            measure: Measure::Disk,
            padding: 2.0,
            header: 20.0,
            limit: 10_000,
        }
    }
}

/// Um retângulo do treemap.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tile {
    /// Área inteira do item.
    pub rect: Rect,
    /// Altura da faixa com o nome, ou zero se ela não couber.
    pub header: f32,
    /// Margem até o conteúdo.
    pub padding: f32,
}

impl Tile {
    /// Área do conteúdo, sem a margem e a faixa.
    #[must_use]
    pub fn content(&self) -> Rect {
        Rect {
            left: self.rect.left + self.padding,
            top: self.rect.top + self.padding + self.header,
            right: self.rect.right - self.padding,
            bottom: self.rect.bottom - self.padding,
        }
    }
}

/// Calcula o treemap de uma pasta em `area`.
///
/// Itens com menos de 9 pixels de área viram uma forma só por pasta. Uma pasta
/// em que nada seria visível fica fechada. Devolve `None` se o item não
/// existir.
///
/// ```
/// use hectare_core::{Batch, ByteSize, Item, TreeBuilder};
/// use hectare_viz::{Rect, TreemapOptions, treemap};
///
/// let mut builder = TreeBuilder::new(b"/")?;
/// let mut batch = Batch::new(builder.root_dir());
/// for (name, size) in [(b"a", 300), (b"b", 100)] {
///     let size = ByteSize::new(size);
///     batch.push(name, Item::file(size, size))?;
/// }
/// builder.add(&batch)?;
/// let tree = builder.finish()?;
///
/// let area = Rect::from_size(80.0, 50.0);
/// let chart = treemap(&tree, tree.root().id(), area, &TreemapOptions::default())
///     .expect("a raiz existe");
/// assert_eq!(chart.cells()[1].shape.rect, Rect::from_size(60.0, 50.0));
/// # Ok::<(), hectare_core::TreeError>(())
/// ```
#[must_use]
pub fn treemap(
    tree: &Tree,
    folder: NodeId,
    area: Rect,
    options: &TreemapOptions,
) -> Option<Chart<Tile>> {
    let tile = Tile {
        rect: area,
        ..Tile::default()
    };
    let limit = options.limit;
    build(tree, folder, options.measure, limit, tile, options)
}

impl Layout for TreemapOptions {
    type Shape = Tile;

    const SMALLER_LAST: bool = false;

    fn open(&self, folder: &mut Tile, depth: u16) -> Option<f64> {
        // O nome da pasta escolhida aparece fora do gráfico.
        if depth > 0 {
            let (width, height) = (folder.rect.width(), folder.rect.height());
            let small = width.min(height) < 7.0 * self.padding;
            folder.padding = if small {
                self.padding / 4.0
            } else {
                self.padding
            };
            if width >= 3.0 * self.header && height >= 2.5 * self.header {
                folder.header = self.header;
            }
        }
        let content = folder.content();
        let (width, height) = (f64::from(content.width()), f64::from(content.height()));
        // Escrito assim, também recusa uma área inválida (NaN).
        let visible = width >= 1.0 && height >= 1.0 && width * height >= MIN_AREA;
        visible.then_some(MIN_AREA / (width * height))
    }

    fn place(&self, folder: &Tile, sizes: &[u64], mut put: impl FnMut(Tile)) {
        squarify(sizes, folder.content(), |rect| {
            put(Tile {
                rect,
                ..Tile::default()
            });
        });
    }
}

/// Divide `area` entre `sizes`, que vêm do maior para o menor.
///
/// Forma uma fileira por vez, ao longo do lado mais curto do espaço que sobra.
/// Um item entra na fileira enquanto isso não piora o pior formato dela.
fn squarify(sizes: &[u64], area: Rect, mut put: impl FnMut(Rect)) {
    let total: f64 = sizes.iter().map(|&size| size as f64).sum();
    let [mut left, mut top, right, bottom] =
        [area.left, area.top, area.right, area.bottom].map(f64::from);
    let scale = (right - left) * (bottom - top) / total;
    let mut rest = sizes;
    while !rest.is_empty() {
        let (width, height) = (right - left, bottom - top);
        let vertical = width >= height;
        let side = width.min(height);
        let (count, sum) = row(rest, side, scale);
        let (items, after) = rest.split_at(count);
        rest = after;

        // A última fileira vai até a borda. Quando o que sobra é quase nada, a
        // conta teria um erro grande.
        let (near, far_end) = if vertical {
            (left, right)
        } else {
            (top, bottom)
        };
        let far = if rest.is_empty() {
            far_end
        } else {
            (near + sum * scale / side).min(far_end)
        };
        let from = if vertical { top } else { left };
        let mut before = 0.0;
        let mut start = from;
        for &size in items {
            before += size as f64;
            let end = from + side * (before / sum);
            let [left, top, right, bottom] = if vertical {
                [near, start, far, end]
            } else {
                [start, near, end, far]
            }
            .map(|edge| edge as f32);
            put(Rect {
                left,
                top,
                right,
                bottom,
            });
            start = end;
        }
        if vertical {
            left = far;
        } else {
            top = far;
        }
    }
}

/// Quantos itens entram na próxima fileira, e a soma deles.
fn row(sizes: &[u64], side: f64, scale: f64) -> (usize, f64) {
    let Some((&largest, others)) = sizes.split_first() else {
        return (0, 0.0);
    };
    let largest = largest as f64;
    let side = side * side / scale;
    let worst = |sum: f64, smallest: f64| {
        let square = sum * sum;
        (side * largest / square).max(square / (side * smallest))
    };
    let (mut count, mut sum, mut current) = (1, largest, worst(largest, largest));
    for &size in others {
        let size = size as f64;
        let next = worst(sum + size, size);
        if next > current {
            break;
        }
        count += 1;
        sum += size;
        current = next;
    }
    (count, sum)
}
