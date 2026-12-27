use super::{SunburstOptions, sunburst};
use crate::{Arc, Chart, Key};
use hectare_core::{ByteSize, Tree};
use hectare_testkit::nested::{self, dir, file};
use proptest::prelude::*;
use std::{collections::HashSet, f32::consts::TAU};

fn draw(tree: &Tree, radius: f32, options: &SunburstOptions) -> Chart<Arc> {
    sunburst(tree, tree.root().id(), radius, options).unwrap()
}

/// Confere as regras que valem para qualquer sunburst.
fn check(tree: &Tree, chart: &Chart<Arc>, radius: f32, options: &SunburstOptions) {
    let cells = chart.cells();
    assert!(cells.len() <= options.limit.max(1));
    let keys: HashSet<Key> = cells.iter().map(|cell| cell.key).collect();
    assert_eq!(keys.len(), cells.len(), "chave repetida");
    let deepest = cells
        .iter()
        .map(|cell| cell.shape.outer)
        .fold(0.0, f32::max);
    assert!(deepest <= radius * 1.000_01);
    // Sem o limite, os anéis usados ocupam o raio inteiro.
    if cells.len() > 1 && cells.len() + 2 <= options.limit {
        assert!(deepest >= radius * 0.999_99, "sobrou espaço: {deepest}");
    }

    for cell in cells {
        let (arc, children) = (cell.shape, chart.children(cell));
        assert!(cell.depth <= options.levels.max(1));
        let (Some(first), Some(last)) = (children.first(), children.last()) else {
            continue;
        };
        let Key::Item(id) = cell.key else {
            panic!("a soma dos menores não tem conteúdo");
        };
        assert_eq!(cell.size, tree.get(id).unwrap().disk());
        assert_eq!((first.shape.start, last.shape.end), (arc.start, arc.end));
        let sum = children.iter().map(|child| child.size);
        assert_eq!(ByteSize::checked_sum(sum), Some(cell.size));
        for pair in children.windows(2) {
            assert_eq!(pair[0].shape.end, pair[1].shape.start);
            assert!(pair[0].size >= pair[1].size || pair[1].key == Key::Smaller(id));
            assert_ne!(
                pair[0].key,
                Key::Smaller(id),
                "a soma dos menores é a última"
            );
        }
        for child in children {
            assert_eq!(child.depth, cell.depth + 1);
            assert_eq!(child.shape.inner, arc.outer);
            assert!(child.shape.outer > child.shape.inner);
            assert!(child.shape.start <= child.shape.end);
            let part = child.size.bytes() as f64 / cell.size.bytes() as f64;
            let expected = part * f64::from(arc.end - arc.start);
            let error = (f64::from(child.shape.end - child.shape.start) - expected).abs();
            assert!(
                error * f64::from(radius) <= 0.01,
                "erro de {error} radianos"
            );
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn follows_the_rules_for_any_tree(
        items in nested::items(),
        radius in 70.0_f32..1500.0,
        hole in 0.0_f32..60.0,
        levels in 0..8_u16,
        limit in prop_oneof![Just(3_000_usize), 0..40_usize],
    ) {
        let tree = nested::tree(&items).unwrap();
        let options = SunburstOptions { hole, levels, limit, ..SunburstOptions::default() };
        check(&tree, &draw(&tree, radius, &options), radius, &options);
    }
}

#[test]
fn each_level_is_a_ring() {
    let tree =
        nested::tree(&[dir("a", vec![file("x", 50), file("y", 25)]), file("b", 25)]).unwrap();
    let chart = draw(&tree, 100.0, &SunburstOptions::default());
    let arcs: Vec<_> = chart.cells().iter().map(|cell| cell.shape).collect();
    let arc = |start: f32, end: f32, inner, outer| Arc {
        start: start * TAU,
        end: end * TAU,
        inner,
        outer,
    };
    // Só há dois níveis, e eles ocupam o raio inteiro.
    let expected = [
        arc(0.0, 1.0, 0.0, 60.0),
        arc(0.0, 0.75, 60.0, 80.0),
        arc(0.75, 1.0, 60.0, 80.0),
        arc(0.0, 0.5, 80.0, 100.0),
        arc(0.5, 0.75, 80.0, 100.0),
    ];
    assert_eq!(arcs, expected);
}

#[test]
fn stops_at_the_last_ring() {
    let mut items = vec![file("a", 10)];
    for _ in 0..20 {
        items = vec![dir("p", items)];
    }
    let tree = nested::tree(&items).unwrap();
    let chart = draw(&tree, 300.0, &SunburstOptions::default());
    assert_eq!(chart.cells().len(), 7);
    assert!(!chart.cells()[6].is_open());
}

#[test]
fn folder_with_only_tiny_items_stays_closed() {
    let items: Vec<_> = (0..5_000)
        .map(|index| file(&format!("{index}"), 5))
        .collect();
    let tree = nested::tree(&[dir("cheia", items)]).unwrap();
    let options = SunburstOptions::default();
    assert_eq!(draw(&tree, 200.0, &options).cells().len(), 2);
    let full = tree.children(tree.root().id()).next().unwrap().id();
    let chart = sunburst(&tree, full, 200.0, &options).unwrap();
    assert_eq!(chart.cells()[1].key, Key::Smaller(full));
}

#[test]
fn invalid_radius_shows_only_the_center() {
    let tree = nested::tree(&[file("a", 10)]).unwrap();
    for radius in [0.0, -1.0, 30.0, 60.5, f32::NAN] {
        let chart = draw(&tree, radius, &SunburstOptions::default());
        assert_eq!(chart.cells().len(), 1, "raio {radius}");
    }
}
