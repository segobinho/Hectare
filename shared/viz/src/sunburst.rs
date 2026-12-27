//! Sunburst: um anel por nível de pasta, com ângulo proporcional ao tamanho.

use crate::{
    Arc, Chart, Measure,
    chart::{Layout, build},
};
use hectare_core::{NodeId, Tree};
use std::f32::consts::TAU;

#[cfg(test)]
mod tests;

/// Comprimento mínimo de uma fatia, em pixels, na borda de fora.
const MIN_LENGTH: f64 = 3.0;

/// Escolhas do sunburst.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunburstOptions {
    /// Tamanho representado.
    pub measure: Measure,
    /// Raio do círculo central, que é a pasta escolhida.
    pub hole: f32,
    /// Máximo de anéis.
    pub levels: u16,
    /// Máximo de fatias.
    pub limit: usize,
}

impl Default for SunburstOptions {
    fn default() -> Self {
        Self {
            measure: Measure::Disk,
            hole: 60.0,
            levels: 6,
            limit: 3_000,
        }
    }
}

/// Calcula o sunburst de uma pasta, com o centro na origem.
///
/// Se houver menos níveis que o máximo, os anéis ficam mais largos e ocupam
/// todo o raio. Fatias com menos de 3 pixels na borda de fora viram uma só por
/// pasta. Uma pasta em que nada seria visível fica fechada. Devolve `None` se
/// o item não existir.
#[must_use]
pub fn sunburst(
    tree: &Tree,
    folder: NodeId,
    radius: f32,
    options: &SunburstOptions,
) -> Option<Chart<Arc>> {
    let center = Arc {
        start: 0.0,
        end: TAU,
        inner: 0.0,
        outer: options.hole.min(radius),
    };
    let draw = |levels| {
        let rings = Rings {
            width: (radius - center.outer) / f32::from(levels),
            levels,
        };
        let limit = options.limit;
        build(tree, folder, options.measure, limit, center, &rings)
    };
    let chart = draw(options.levels.max(1))?;
    let used = chart.cells().iter().map(|cell| cell.depth).max();
    match used {
        Some(used) if (1..options.levels).contains(&used) => draw(used),
        _ => Some(chart),
    }
}

struct Rings {
    width: f32,
    levels: u16,
}

impl Layout for Rings {
    type Shape = Arc;

    const SMALLER_LAST: bool = true;

    fn open(&self, folder: &mut Arc, depth: u16) -> Option<f64> {
        if depth >= self.levels || self.width.is_nan() || self.width < 1.0 {
            return None;
        }
        let length = f64::from(folder.end - folder.start) * f64::from(folder.outer + self.width);
        (length >= MIN_LENGTH).then_some(MIN_LENGTH / length)
    }

    fn place(&self, folder: &Arc, sizes: &[u64], mut put: impl FnMut(Arc)) {
        let total: f64 = sizes.iter().map(|&size| size as f64).sum();
        let (from, to) = (f64::from(folder.start), f64::from(folder.end));
        let mut before = 0.0;
        let mut start = folder.start;
        for &size in sizes {
            before += size as f64;
            let end = (from + (to - from) * (before / total)) as f32;
            put(Arc {
                start,
                end,
                inner: folder.outer,
                outer: folder.outer + self.width,
            });
            start = end;
        }
    }
}
