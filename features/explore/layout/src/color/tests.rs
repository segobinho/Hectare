use super::{Age, ColorBy, Palette, Rgb, Tone, tones};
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
        (366, Age::ThreeYears),
        (1_095, Age::ThreeYears),
        (1_096, Age::Older),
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
fn depth_starts_at_the_chosen_folder_and_stops_at_the_last_color() {
    let tree = nested::tree(&[dir("a", vec![file("x", 1)])]).unwrap();
    let tones = tones(&tree, &draw(&tree, 400.0), ColorBy::Depth);
    assert_eq!(tones, [Tone::Depth(0), Tone::Depth(1), Tone::Depth(2)]);
    let palette = Palette::DARK;
    assert_eq!(palette.color(Tone::Depth(900)), palette.depths[6]);
}

#[test]
fn every_tone_uses_its_own_color() {
    let palette = Palette::DARK;
    assert_eq!(palette.color(Tone::Kind(FileKind::Video)), palette.kinds[0]);
    assert_eq!(palette.color(Tone::Kind(FileKind::Other)), palette.kinds[7]);
    assert_eq!(palette.color(Tone::Age(Age::Older)), palette.ages[4]);
    assert_eq!(palette.color(Tone::Undated), palette.undated);
    assert_eq!(palette.color(Tone::Smaller), palette.smaller);
}

/// Matrizes de Machado, Oliveira e Fernandes (2009), para a perda total de um
/// tipo de cone, em RGB linear.
const VISIONS: [(&str, [[f64; 3]; 3]); 4] = [
    ("comum", [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
    (
        "protanopia",
        [
            [0.152_286, 1.052_583, -0.204_868],
            [0.114_503, 0.786_281, 0.099_216],
            [-0.003_882, -0.048_116, 1.051_998],
        ],
    ),
    (
        "deuteranopia",
        [
            [0.367_322, 0.860_646, -0.227_968],
            [0.280_085, 0.672_501, 0.047_413],
            [-0.011_820, 0.042_940, 0.968_881],
        ],
    ),
    (
        "tritanopia",
        [
            [1.255_528, -0.076_749, -0.178_779],
            [-0.078_411, 0.930_809, 0.147_602],
            [0.004_733, 0.691_367, 0.303_900],
        ],
    ),
];

fn linear(color: Rgb) -> [f64; 3] {
    [color.0, color.1, color.2].map(|channel| {
        let value = f64::from(channel) / 255.0;
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    })
}

fn apply(matrix: &[[f64; 3]; 3], value: [f64; 3]) -> [f64; 3] {
    matrix.map(|row| row.iter().zip(value).map(|(a, b)| a * b).sum())
}

/// Cor em `OKLab`, em que a distância acompanha a diferença percebida.
fn oklab(linear: [f64; 3]) -> [f64; 3] {
    const TO_CONES: [[f64; 3]; 3] = [
        [0.412_221_470_8, 0.536_332_536_3, 0.051_445_992_9],
        [0.211_903_498_2, 0.680_699_545_1, 0.107_396_956_6],
        [0.088_302_461_9, 0.281_718_837_6, 0.629_978_700_5],
    ];
    const TO_LAB: [[f64; 3]; 3] = [
        [0.210_454_255_3, 0.793_617_785_0, -0.004_072_046_8],
        [1.977_998_495_1, -2.428_592_205_0, 0.450_593_709_9],
        [0.025_904_037_1, 0.782_771_766_2, -0.808_675_766_0],
    ];
    apply(&TO_LAB, apply(&TO_CONES, linear).map(f64::cbrt))
}

/// Diferença entre duas cores, de 0 a cerca de 100.
fn difference(a: Rgb, b: Rgb, vision: &[[f64; 3]; 3]) -> f64 {
    let [a, b] = [a, b]
        .map(|color| oklab(apply(vision, linear(color)).map(|channel| channel.clamp(0.0, 1.0))));
    let sum: f64 = a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum();
    100.0 * sum.sqrt()
}

#[test]
fn every_pair_of_kinds_stays_distinct_in_color_blindness() {
    let kinds = Palette::DARK.kinds;
    for (vision, matrix) in &VISIONS {
        let least = if *vision == "comum" { 15.0 } else { 8.0 };
        for (index, &a) in kinds.iter().enumerate() {
            for &b in &kinds[index + 1..] {
                let found = difference(a, b, matrix);
                assert!(found >= least, "{a:?} e {b:?}, visão {vision}: {found:.1}");
            }
        }
    }
}

#[test]
fn ordered_colors_get_lighter_in_every_vision() {
    let palette = Palette::DARK;
    for (vision, matrix) in &VISIONS {
        for colors in [&palette.ages[..], &palette.depths[..]] {
            let light = colors
                .iter()
                .map(|&color| oklab(apply(matrix, linear(color)))[0]);
            let light: Vec<f64> = light.collect();
            let steps = light.windows(2).map(|pair| pair[1] - pair[0]);
            assert!(
                steps.clone().all(|step| step >= 0.05),
                "{vision}: {light:?}"
            );
        }
    }
}
