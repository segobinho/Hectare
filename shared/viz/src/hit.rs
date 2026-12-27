//! Qual forma está em uma posição.

use crate::{Arc, Cell, Chart, Point, Tile};
use std::f64::consts::TAU;

#[cfg(test)]
mod tests;

impl Chart<Tile> {
    /// Retângulo mais interno que contém o ponto.
    ///
    /// Na margem ou na faixa de uma pasta, é a própria pasta. Desce de pasta em
    /// pasta, sem olhar o que está fora do caminho.
    #[must_use]
    pub fn hit(&self, point: Point) -> Option<&Cell<Tile>> {
        let inside = |cell: &&Cell<Tile>| cell.shape.rect.contains(point);
        let mut found = self.cells().first().filter(inside)?;
        while let Some(child) = self.children(found).iter().find(inside) {
            found = child;
        }
        Some(found)
    }
}

impl Chart<Arc> {
    /// Fatia que contém o ponto, medido a partir do centro.
    #[must_use]
    pub fn hit(&self, point: Point) -> Option<&Cell<Arc>> {
        let radius = point.x.hypot(point.y);
        let mut found = self.cells().first()?;
        if radius.is_nan() {
            return None;
        }
        let angle = f64::from(point.x)
            .atan2(-f64::from(point.y))
            .rem_euclid(TAU) as f32;
        while radius >= found.shape.outer {
            let slices = self.children(found);
            let after = slices.partition_point(|slice| slice.shape.end <= angle);
            // Um ângulo logo antes da volta completa pode ser arredondado
            // para ela. Ele pertence à última fatia.
            let slice = slices.get(after).or_else(|| slices.last())?;
            if !(slice.shape.start..=slice.shape.end).contains(&angle) {
                return None;
            }
            found = slice;
        }
        Some(found)
    }
}
