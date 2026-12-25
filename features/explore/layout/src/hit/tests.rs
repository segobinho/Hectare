use crate::{
    Arc, Cell, Chart, Key, Point, Rect, SunburstOptions, TreemapOptions, sunburst, treemap,
};
use hectare_testkit::nested::{self, dir, file};
use proptest::prelude::*;
use std::f32::consts::TAU;

/// Última forma, em ordem de pintura, que passa no teste. É a que se vê.
fn painted_last<S>(chart: &Chart<S>, inside: impl Fn(&S) -> bool) -> Option<Key> {
    let mut cells = chart.cells().iter().rev();
    cells.find(|cell| inside(&cell.shape)).map(|cell| cell.key)
}

fn key<S>(cell: Option<&Cell<S>>) -> Option<Key> {
    cell.map(|cell| cell.key)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    #[test]
    fn treemap_agrees_with_checking_every_shape(
        items in nested::items(),
        points in prop::collection::vec((-10.0_f32..810.0, -10.0_f32..610.0), 100),
    ) {
        let tree = nested::tree(&items).unwrap();
        let area = Rect::from_size(800.0, 600.0);
        let chart = treemap(&tree, tree.root().id(), area, &TreemapOptions::default()).unwrap();
        // Além de pontos sorteados, os cantos, onde a borda decide.
        let corners = chart.cells().iter().map(|cell| (cell.shape.rect.left, cell.shape.rect.top));
        for (x, y) in points.into_iter().chain(corners) {
            let point = Point { x, y };
            let expected = painted_last(&chart, |tile| tile.rect.contains(point));
            prop_assert_eq!(key(chart.hit(point)), expected);
        }
    }

    #[test]
    fn sunburst_agrees_with_checking_every_shape(
        items in nested::items(),
        points in prop::collection::vec((0.0..TAU, 0.0_f32..320.0), 100),
    ) {
        let tree = nested::tree(&items).unwrap();
        let options = SunburstOptions::default();
        let chart = sunburst(&tree, tree.root().id(), 300.0, &options).unwrap();
        for (angle, radius) in points {
            // Perto da borda entre duas fatias, qualquer uma das duas serve.
            let near = |arc: &Arc| [arc.start, arc.end].iter()
                .any(|edge| (edge - angle).abs() * radius < 0.01);
            if chart.cells().iter().any(|cell| near(&cell.shape)) {
                continue;
            }
            let point = Point { x: radius * angle.sin(), y: -radius * angle.cos() };
            let expected = painted_last(&chart, |arc| {
                (arc.start..arc.end).contains(&angle) && (arc.inner..arc.outer).contains(&radius)
            });
            prop_assert_eq!(key(chart.hit(point)), expected);
        }
    }
}

#[test]
fn margin_and_name_strip_belong_to_the_folder() {
    let tree = nested::tree(&[dir("a", vec![file("x", 50)])]).unwrap();
    let area = Rect::from_size(200.0, 100.0);
    let chart = treemap(&tree, tree.root().id(), area, &TreemapOptions::default()).unwrap();
    let depth = |x, y| chart.hit(Point { x, y }).map(|cell| cell.depth);
    assert_eq!(depth(1.0, 50.0), Some(1), "margem");
    assert_eq!(depth(100.0, 10.0), Some(1), "faixa com o nome");
    assert_eq!(depth(100.0, 50.0), Some(2), "arquivo");
    assert_eq!(depth(200.0, 50.0), None, "fora");
    assert_eq!(depth(f32::NAN, 50.0), None);
}

#[test]
fn sunburst_finds_center_rings_and_outside() {
    let tree = nested::tree(&[file("a", 75), file("b", 25)]).unwrap();
    let options = SunburstOptions::default();
    let chart = sunburst(&tree, tree.root().id(), 100.0, &options).unwrap();
    let size = |x, y| chart.hit(Point { x, y }).map(|cell| cell.size.bytes());
    assert_eq!(size(0.0, 0.0), Some(100), "centro");
    assert_eq!(size(0.0, -80.0), Some(75), "alto");
    assert_eq!(size(-1e-6, -80.0), Some(25), "logo antes da volta completa");
    assert_eq!(size(0.0, 80.0), Some(75), "baixo");
    assert_eq!(size(-80.0, -1.0), Some(25), "esquerda");
    assert_eq!(size(0.0, -100.0), None, "fora");
    assert_eq!(size(f32::NAN, 0.0), None);
}
