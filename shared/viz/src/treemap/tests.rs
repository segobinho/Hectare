use super::{Tile, TreemapOptions, squarify, treemap};
use crate::{Chart, Key, Measure, Rect};
use hectare_core::{ByteSize, EntryKind, Tree};
use hectare_testkit::nested::{self, dir, file};
use proptest::prelude::*;
use std::collections::HashSet;

const HD: Rect = Rect::from_size(1920.0, 1080.0);

fn draw(tree: &Tree, area: Rect, options: &TreemapOptions) -> Chart<Tile> {
    treemap(tree, tree.root().id(), area, options).unwrap()
}

fn area(rect: &Rect) -> f64 {
    (f64::from(rect.right) - f64::from(rect.left)) * (f64::from(rect.bottom) - f64::from(rect.top))
}

fn overlap(a: &Rect, b: &Rect) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

fn is_inside(inner: &Rect, outer: &Rect) -> bool {
    inner.left >= outer.left
        && inner.top >= outer.top
        && inner.right <= outer.right
        && inner.bottom <= outer.bottom
        && inner.left <= inner.right
        && inner.top <= inner.bottom
}

/// Confere as regras que valem para qualquer treemap.
fn check(tree: &Tree, chart: &Chart<Tile>, limit: usize) {
    let cells = chart.cells();
    assert!(cells.len() <= limit.max(1));
    let keys: HashSet<Key> = cells.iter().map(|cell| cell.key).collect();
    assert_eq!(keys.len(), cells.len(), "chave repetida");

    for cell in cells {
        let children = chart.children(cell);
        assert_eq!(cell.is_open(), !children.is_empty());
        let Key::Item(id) = cell.key else {
            assert!(children.is_empty() && cell.count > 0);
            continue;
        };
        assert_eq!(cell.size, tree.get(id).unwrap().disk());
        let content = cell.shape.content();
        if children.is_empty() {
            check_closed(tree, chart, cell, limit);
            continue;
        }
        let sum = children.iter().map(|child| child.size);
        assert_eq!(ByteSize::checked_sum(sum), Some(cell.size));
        let shown: u32 = children.iter().map(|child| child.count).sum();
        let sized = tree.children(id).filter(|item| item.disk().bytes() > 0);
        assert_eq!(shown as usize, sized.count());
        let smaller = children
            .iter()
            .filter(|child| child.key == Key::Smaller(id));
        assert!(smaller.count() <= 1);
        assert!(children.windows(2).all(|pair| pair[0].size >= pair[1].size));

        let mut covered = 0.0;
        for (index, child) in children.iter().enumerate() {
            let rect = &child.shape.rect;
            assert_eq!(child.depth, cell.depth + 1);
            assert!(is_inside(rect, &content), "{rect:?} fora de {content:?}");
            for other in &children[index + 1..] {
                assert!(!overlap(rect, &other.shape.rect), "{rect:?} e {other:?}");
            }
            let part = child.size.bytes() as f64 / cell.size.bytes() as f64;
            let error = (area(rect) - part * area(&content)).abs();
            assert!(error <= 1.0, "erro de {error} em {rect:?}");
            covered += area(rect);
        }
        // O conteúdo encosta nas bordas, sem fresta por arredondamento.
        let edge = |of: fn(&Rect) -> f32| {
            let edges = children.iter().map(|child| of(&child.shape.rect));
            edges.fold(f32::MIN, f32::max)
        };
        assert_eq!(edge(|rect| rect.right), content.right);
        assert_eq!(edge(|rect| rect.bottom), content.bottom);
        let error = (covered - area(&content)).abs();
        assert!(error <= 1.0, "faltam {error} em {content:?}");
    }
}

/// Uma pasta só fica fechada se nada dela seria visível.
fn check_closed(tree: &Tree, chart: &Chart<Tile>, cell: &crate::Cell<Tile>, limit: usize) {
    let Key::Item(id) = cell.key else { return };
    let rect = &cell.shape.rect;
    let is_full = chart.cells().len() + 2 > limit;
    if is_full || cell.size == ByteSize::ZERO || rect.width().min(rect.height()) < 5.0 {
        return;
    }
    let pixels = area(rect) / cell.size.bytes() as f64;
    for item in tree.children(id) {
        let size = item.disk().bytes() as f64 * pixels;
        assert!(size < 40.0, "{size} pixels escondidos em uma pasta fechada");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn follows_the_rules_for_any_tree(
        items in nested::items(),
        width in 1.0_f32..3840.0,
        height in 1.0_f32..2160.0,
        left in 0.0_f32..500.0,
        limit in prop_oneof![Just(10_000_usize), 0..40_usize],
        padding in prop_oneof![Just(2.0_f32), 0.0..6.0_f32],
    ) {
        let tree = nested::tree(&items).unwrap();
        let area = Rect { left, top: left / 2.0, right: left + width, bottom: left / 2.0 + height };
        let options = TreemapOptions { limit, padding, ..TreemapOptions::default() };
        check(&tree, &draw(&tree, area, &options), limit);
    }
}

#[test]
fn matches_the_example_of_the_original_article() {
    let mut rects = Vec::new();
    squarify(&[6, 6, 4, 3, 2, 2, 1], Rect::from_size(6.0, 4.0), |rect| {
        rects.push(
            [rect.left, rect.top, rect.right, rect.bottom].map(|edge| (edge * 100.0).round()),
        );
    });
    let expected = [
        [0.0, 0.0, 300.0, 200.0],
        [0.0, 200.0, 300.0, 400.0],
        [300.0, 0.0, 471.0, 233.0],
        [471.0, 0.0, 600.0, 233.0],
        [300.0, 233.0, 420.0, 400.0],
        [420.0, 233.0, 540.0, 400.0],
        [540.0, 233.0, 600.0, 400.0],
    ];
    assert_eq!(rects, expected);
}

#[test]
fn last_row_reaches_the_corner_even_when_almost_nothing_is_left() {
    for shift in 30..60 {
        let mut last = Rect::default();
        squarify(&[1 << shift, 3, 1], HD, |rect| last = rect);
        assert_eq!((last.right, last.bottom), (1920.0, 1080.0), "2^{shift}");
    }
}

#[test]
fn equal_items_are_close_to_squares() {
    let mut worst = 1.0_f32;
    squarify(&[1; 1_000], HD, |rect| {
        let (width, height) = (rect.width(), rect.height());
        worst = worst.max(width.max(height) / width.min(height));
    });
    assert!(worst < 1.6, "pior formato: {worst}");
}

#[test]
fn empty_folder_and_zero_sizes_show_only_the_folder() {
    for items in [vec![], vec![file("a", 0), dir("b", vec![])]] {
        let tree = nested::tree(&items).unwrap();
        let chart = draw(&tree, HD, &TreemapOptions::default());
        assert_eq!(chart.cells().len(), 1);
        assert!(!chart.cells()[0].is_open());
    }
}

#[test]
fn invalid_area_shows_only_the_folder() {
    let tree = nested::tree(&[file("a", 10)]).unwrap();
    for (width, height) in [(0.0, 0.0), (-5.0, -5.0), (f32::NAN, 10.0), (0.5, 900.0)] {
        let chart = draw(
            &tree,
            Rect::from_size(width, height),
            &TreemapOptions::default(),
        );
        assert_eq!(chart.cells().len(), 1, "{width} por {height}");
    }
}

#[test]
fn missing_item_has_no_chart() {
    let tree = nested::tree(&[file("a", 10)]).unwrap();
    let id = tree.children(tree.root().id()).next().unwrap().id();
    let mut edit = tree.edit();
    edit.remove(id).unwrap();
    let tree = edit.finish().unwrap();
    assert_eq!(treemap(&tree, id, HD, &TreemapOptions::default()), None);
}

#[test]
fn small_items_become_one_shape_in_the_order_of_size() {
    let mut items = vec![file("enorme", 1_000_000), file("médio", 2_000)];
    items.extend((0..5_000).map(|index| file(&format!("{index}"), 1)));
    let tree = nested::tree(&items).unwrap();
    let chart = draw(
        &tree,
        Rect::from_size(400.0, 300.0),
        &TreemapOptions::default(),
    );
    let root = tree.root().id();
    let [_, huge, smaller, medium] = chart.cells() else {
        panic!("{:?}", chart.cells());
    };
    assert_eq!(huge.size.bytes(), 1_000_000);
    assert_eq!((smaller.key, smaller.count), (Key::Smaller(root), 5_000));
    assert_eq!(medium.size.bytes(), 2_000);
}

#[test]
fn chosen_folder_opens_even_if_nothing_is_visible() {
    let items: Vec<_> = (0..1_000)
        .map(|index| file(&format!("{index}"), 5))
        .collect();
    let tree = nested::tree(&[dir("cheia", items)]).unwrap();
    let full = tree.children(tree.root().id()).next().unwrap().id();
    let area = Rect::from_size(50.0, 50.0);
    let options = TreemapOptions::default();

    let chart = treemap(&tree, full, area, &options).unwrap();
    assert_eq!(chart.cells()[1].key, Key::Smaller(full));
    // Vista de fora, ela fica fechada, e não com um bloco cinza dentro.
    let chart = draw(&tree, area, &options);
    assert_eq!(chart.cells().len(), 2);
}

#[test]
fn limit_keeps_the_largest_items_and_folders() {
    let items: Vec<_> = (1..=100)
        .map(|size| file(&format!("{size}"), size))
        .collect();
    let tree =
        nested::tree(&[dir("a", items), dir("b", vec![file("x", 9), file("y", 8)])]).unwrap();
    let options = TreemapOptions {
        limit: 13,
        ..TreemapOptions::default()
    };
    let chart = draw(&tree, HD, &options);
    let [_, a, b, ..] = chart.cells() else {
        panic!("faltam formas");
    };
    assert_eq!(chart.cells().len(), 13);
    assert!(a.is_open() && !b.is_open());
    let mut sizes: Vec<_> = chart
        .children(a)
        .iter()
        .map(|cell| cell.size.bytes())
        .collect();
    assert_eq!(sizes.remove(0), (1..=91).sum::<u64>());
    assert_eq!(sizes, [100, 99, 98, 97, 96, 95, 94, 93, 92]);
}

#[test]
fn folder_needs_room_for_an_item_and_the_sum_of_the_others() {
    let tree = nested::tree(&[file("a", 1)]).unwrap();
    for (limit, cells) in [(0, 1), (1, 1), (2, 1), (3, 2)] {
        let options = TreemapOptions {
            limit,
            ..TreemapOptions::default()
        };
        assert_eq!(draw(&tree, HD, &options).cells().len(), cells, "{limit}");
    }
}

#[test]
fn name_strip_only_appears_when_it_fits() {
    let tree = nested::tree(&[
        dir("grande", vec![file("a", 900)]),
        dir("pequena", vec![file("b", 1)]),
    ])
    .unwrap();
    let chart = draw(
        &tree,
        Rect::from_size(300.0, 200.0),
        &TreemapOptions::default(),
    );
    let headers: Vec<_> = chart
        .cells()
        .iter()
        .filter(|cell| cell.is_open())
        .map(|cell| (cell.shape.header, cell.shape.padding))
        .collect();
    assert_eq!(headers[0], (0.0, 0.0), "a pasta escolhida não tem faixa");
    assert_eq!(headers[1], (20.0, 2.0));
    assert!(headers[2..].iter().all(|&(header, _)| header == 0.0));
}

#[test]
fn can_represent_the_content_size() {
    use hectare_core::{Batch, Item, TreeBuilder};
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let mut batch = Batch::new(builder.root_dir());
    let sizes = [("a", 100, 1), ("b", 1, 100)];
    for (name, disk, logical) in sizes {
        let item = Item::file(ByteSize::new(disk), ByteSize::new(logical));
        batch.push(name.as_bytes(), item).unwrap();
    }
    builder.add(&batch).unwrap();
    let tree = builder.finish().unwrap();
    for (measure, first) in [(Measure::Disk, b"a"), (Measure::Logical, b"b")] {
        let options = TreemapOptions {
            measure,
            ..TreemapOptions::default()
        };
        let chart = draw(&tree, HD, &options);
        let Key::Item(id) = chart.cells()[1].key else {
            panic!("a primeira forma é um item");
        };
        assert_eq!(tree.get(id).unwrap().name(), first);
        assert_eq!(chart.cells()[1].size.bytes(), 100);
        assert_eq!(chart.measure(), measure);
    }
}

#[test]
fn deep_single_folders_stop_at_the_available_space() {
    let mut items = vec![file("a", 10)];
    for _ in 0..3_000 {
        items = vec![dir("p", items)];
    }
    let tree = nested::tree(&items).unwrap();
    let chart = draw(&tree, HD, &TreemapOptions::default());
    check(&tree, &chart, 10_000);
    assert!(chart.cells().len() < 200);
    let last = chart.cells().last().unwrap();
    let Key::Item(id) = last.key else { panic!() };
    assert_eq!(tree.get(id).unwrap().kind(), EntryKind::Dir);
}
