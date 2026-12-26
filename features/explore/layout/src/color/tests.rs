use super::{Age, ColorBy, Tone, tones};
use crate::{Chart, FileKind, Key, Rect, SunburstOptions, TreemapOptions, sunburst, treemap};
use hectare_core::{EntryKind, NodeId, Timestamp, Tree};
use hectare_testkit::nested::{self, Nested, dir, file};
use proptest::prelude::*;

const DAY: i64 = 86_400;

fn draw(tree: &Tree, width: f32) -> Chart<crate::Tile> {
    let area = Rect::from_size(width, 300.0);
    treemap(tree, tree.root().id(), area, &TreemapOptions::default()).unwrap()
}

/// Tipo que mais pesa, somado de novo para cada pasta.
fn slow_dominant(tree: &Tree, id: NodeId) -> FileKind {
    fn sum(tree: &Tree, id: NodeId, sizes: &mut [u64; 8]) {
        for entry in tree.children(id) {
            sizes[FileKind::of(&entry) as usize] += if entry.kind() == EntryKind::Dir {
                sum(tree, entry.id(), sizes);
                0
            } else {
                entry.disk().bytes()
            };
        }
    }
    let mut sizes = [0; 8];
    sum(tree, id, &mut sizes);
    let most = *sizes.iter().max().unwrap();
    let first = sizes.iter().position(|&size| size == most && size > 0);
    first.map_or(FileKind::Other, |index| FileKind::ALL[index])
}

fn check_kinds<S>(tree: &Tree, chart: &Chart<S>) {
    let tones = tones(tree, chart, ColorBy::Kind);
    assert_eq!(tones.len(), chart.cells().len());
    for (cell, tone) in chart.cells().iter().zip(tones) {
        let expected = match cell.key {
            Key::Smaller(_) => Tone::Smaller,
            Key::Item(id) => {
                let entry = tree.get(id).unwrap();
                Tone::Kind(if entry.kind() == EntryKind::Dir {
                    slow_dominant(tree, id)
                } else {
                    FileKind::of(&entry)
                })
            }
        };
        assert_eq!(tone, expected);
    }
}

proptest! {
    #[test]
    fn folder_kind_agrees_with_summing_each_folder_again(
        items in nested::items(),
        width in 10.0_f32..900.0,
    ) {
        let tree = nested::tree(&items).unwrap();
        check_kinds(&tree, &draw(&tree, width));
        let options = SunburstOptions { levels: 3, ..SunburstOptions::default() };
        check_kinds(&tree, &sunburst(&tree, tree.root().id(), width, &options).unwrap());
    }
}

#[test]
fn folder_kind_counts_what_is_too_small_to_show() {
    let mut inside = vec![file("filme.mp4", 1_000)];
    inside.extend((0..5_000).map(|index| file(&format!("{index}.jpg"), 1)));
    let tree = nested::tree(&[dir("mista", inside)]).unwrap();
    let chart = draw(&tree, 100.0);
    let tones = tones(&tree, &chart, ColorBy::Kind);
    assert_eq!(tones[1], Tone::Kind(FileKind::Image));
    assert!(tones.contains(&Tone::Smaller));
    assert!(tones.contains(&Tone::Kind(FileKind::Video)));
}

#[test]
fn tied_kinds_follow_the_legend() {
    let tied = vec![file("a.rs", 5), file("b.jpg", 5), file("c.exe", 5)];
    let tree = nested::tree(&[dir("a", tied), dir("vazia", vec![])]).unwrap();
    let tones = tones(&tree, &draw(&tree, 400.0), ColorBy::Kind);
    assert_eq!(tones[1], Tone::Kind(FileKind::Image));
}

#[test]
fn age_uses_the_given_date() {
    let now = Timestamp::from_unix(2_000 * DAY).unwrap();
    let ages = [
        (-5, Age::Month),
        (30, Age::Month),
        (31, Age::HalfYear),
        (182, Age::HalfYear),
        (183, Age::Year),
        (365, Age::Year),
        (366, Age::TwoYears),
        (730, Age::TwoYears),
        (731, Age::Older),
    ];
    for (days, expected) in ages {
        let modified = Timestamp::from_unix((2_000 - days) * DAY).unwrap();
        assert_eq!(Age::at(now, modified), expected, "{days} dias");
    }
}

#[test]
fn folder_age_is_the_most_recent_item() {
    let old = |name: &str, size, day: i64| Nested::File {
        name: name.into(),
        size,
        modified: u32::try_from(day * DAY).unwrap(),
    };
    let tree = nested::tree(&[
        dir("a", vec![old("velho", 80, 1), old("novo", 20, 1_990)]),
        file("sem data", 10),
    ])
    .unwrap();
    let now = Timestamp::from_unix(2_000 * DAY).unwrap();
    let tones = tones(&tree, &draw(&tree, 400.0), ColorBy::Age { now });
    let expected = [
        Tone::Age(Age::Month),
        Tone::Age(Age::Month),
        Tone::Undated,
        Tone::Age(Age::Older),
        Tone::Age(Age::Month),
    ];
    assert_eq!(tones, expected);
}

#[test]
fn depth_starts_at_the_chosen_folder() {
    let tree = nested::tree(&[dir("a", vec![file("x", 1)])]).unwrap();
    let tones = tones(&tree, &draw(&tree, 400.0), ColorBy::Depth);
    assert_eq!(tones, [Tone::Depth(0), Tone::Depth(1), Tone::Depth(2)]);
}
