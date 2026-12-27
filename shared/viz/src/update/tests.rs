use crate::{Chart, Key, Rect, SunburstOptions, Tile, TreemapOptions, sunburst, treemap};
use hectare_core::{EntryKind, ItemPath, NodeId, Tree};
use hectare_testkit::nested::{self, Nested, dir, file};
use proptest::prelude::*;

const WIDTH: f32 = 800.;
const HEIGHT: f32 = 600.;
const AREA: f32 = WIDTH * HEIGHT;

fn chart(tree: &Tree) -> Chart<Tile> {
    let rect = Rect::from_size(WIDTH, HEIGHT);
    treemap(tree, tree.root().id(), rect, &TreemapOptions::default()).unwrap()
}

fn update(old: &[Nested], new: &[Nested]) -> Option<(Chart<Tile>, Chart<Tile>, Tree)> {
    let (old, new) = (nested::tree(old).unwrap(), nested::tree(new).unwrap());
    let before = chart(&old);
    let after = before.updated(&old, &new, new.root().id(), AREA)?;
    Some((before, after, new))
}

fn id(tree: &Tree, names: &[&str]) -> NodeId {
    let path: ItemPath = names.iter().map(|name| name.as_bytes()).collect();
    tree.find(&path).unwrap()
}

#[test]
fn a_small_change_only_updates_the_numbers() {
    let old = [file("a", 500_000), dir("b", vec![file("c", 400_000)])];
    let new = [file("a", 500_100), dir("b", vec![file("c", 399_000)])];
    let (before, after, tree) = update(&old, &new).unwrap();
    let shapes = |chart: &Chart<Tile>| {
        let cells = chart.cells().iter();
        cells.map(|cell| cell.shape).collect::<Vec<_>>()
    };
    assert_eq!(shapes(&before), shapes(&after));
    for cell in after.cells() {
        let Key::Item(id) = cell.key else {
            panic!("nada foi somado");
        };
        assert_eq!(cell.size, tree.get(id).unwrap().disk());
    }
}

#[test]
fn items_that_trade_places_in_the_order_stay_where_they_are() {
    let old = [file("a", 500_000), file("b", 499_990)];
    let new = [file("a", 500_000), file("b", 500_010)];
    let (before, after, tree) = update(&old, &new).unwrap();
    assert_eq!(after.cells()[1].key, Key::Item(id(&tree, &["a"])));
    assert_eq!(before.cells()[1].shape, after.cells()[1].shape);
}

#[test]
fn a_visible_change_asks_for_another_chart() {
    let old = [file("a", 500_000), file("b", 400_000)];
    assert!(update(&old, &[file("a", 500_000), file("b", 500_000)]).is_none());
    assert!(update(&old, &[file("a", 500_000)]).is_none(), "saiu");
    let arrived = [file("a", 500_000), file("b", 400_000), file("c", 90_000)];
    assert!(update(&old, &arrived).is_none(), "chegou");
    let other_kind = [file("a", 500_000), dir("b", vec![file("c", 400_000)])];
    assert!(update(&old, &other_kind).is_none(), "agora é pasta");
}

#[test]
fn many_small_changes_do_not_add_up_unseen() {
    let old = nested::tree(&[file("a", 500_000), file("b", 500_000)]).unwrap();
    let mut chart = chart(&old);
    let mut last = old;
    let mut steps = 0;
    for step in 1..200 {
        let new = [file("a", 500_000 + step * 1000), file("b", 500_000)];
        let new = nested::tree(&new).unwrap();
        let Some(next) = chart.updated(&last, &new, new.root().id(), AREA) else {
            break;
        };
        (chart, last, steps) = (next, new, step);
    }
    assert!((1..20).contains(&steps), "{steps}");
}

#[test]
fn a_tiny_newcomer_joins_the_smaller_ones() {
    let tiny = (0..50).map(|number| file(&format!("t{number}"), 10));
    let old: Vec<_> = [file("a", 900_000)].into_iter().chain(tiny).collect();
    let new: Vec<_> = old.iter().cloned().chain([file("z", 10)]).collect();
    let (_, after, tree) = update(&old, &new).unwrap();
    let sum = after.cells().iter();
    let mut sum = sum.filter(|cell| matches!(cell.key, Key::Smaller(_)));
    let sum = sum.next().unwrap();
    assert_eq!(sum.key, Key::Smaller(tree.root().id()));
    assert_eq!((sum.count, sum.size.bytes()), (51, 510));
}

/// Toda pasta aberta do gráfico soma o que ela tem.
fn check<S>(chart: &Chart<S>, tree: &Tree) {
    for cell in chart.cells().iter().filter(|cell| cell.is_open()) {
        let Key::Item(id) = cell.key else {
            panic!("a soma dos menores não abre");
        };
        let folder = tree.get(id).unwrap();
        assert_eq!(folder.kind(), EntryKind::Dir);
        assert_eq!(cell.size, folder.disk());
        let shown: u64 = chart.children(cell).iter().map(|c| c.size.bytes()).sum();
        let missing = folder.disk().bytes() - shown;
        // O que ficou de fora caberia em um quadrado de 2 pixels.
        let whole = tree.root().disk().bytes();
        assert!(missing as f64 * f64::from(AREA) <= 4.01 * whole as f64);
        for child in chart.children(cell) {
            if let Key::Item(child_id) = child.key {
                assert_eq!(child.size, tree.get(child_id).unwrap().disk());
                assert_eq!(tree.get(child_id).unwrap().parent(), Some(id));
            }
        }
    }
}

proptest! {
    #[test]
    fn what_stays_matches_the_new_tree(
        sizes in prop::collection::vec((1_u64..50_000, 0_u64..60), 1..40),
        inside in 1_usize..10,
    ) {
        let build = |grown: bool| {
            let files: Vec<_> = sizes
                .iter()
                .enumerate()
                .map(|(index, (size, more))| {
                    file(&format!("f{index}"), size + if grown { *more } else { 0 })
                })
                .collect();
            let folders: Vec<_> = files
                .chunks(inside)
                .enumerate()
                .map(|(index, files)| dir(&format!("d{index}"), files.to_vec()))
                .collect();
            nested::tree(&folders).unwrap()
        };
        let (old, new) = (build(false), build(true));
        let root = new.root().id();
        if let Some(chart) = chart(&old).updated(&old, &new, root, AREA) {
            check(&chart, &new);
        }
        let rings = sunburst(&old, old.root().id(), 300., &SunburstOptions::default()).unwrap();
        if let Some(chart) = rings.updated(&old, &new, root, AREA) {
            check(&chart, &new);
        }
        // Sem mudança nenhuma, é o mesmo gráfico.
        let same = chart(&old).updated(&old, &old, old.root().id(), AREA);
        prop_assert_eq!(same, Some(chart(&old)));
    }
}
