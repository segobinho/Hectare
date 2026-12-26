use super::{AgeFilter, Filter};
use crate::{Cancel, search};
use hectare_core::{Age, ByteSize, FileKind, ItemPath, Timestamp, Tree};
use hectare_testkit::nested::{self, Nested, dir, file};

const DAY: i64 = 86_400;
const TODAY: i64 = 2_000;

fn dated(name: &str, size: u64, days_ago: i64) -> Nested {
    Nested::File {
        name: name.to_owned(),
        size,
        modified: u32::try_from((TODAY - days_ago) * DAY).unwrap(),
    }
}

fn disk() -> Tree {
    nested::tree(&[
        dir(
            "Vídeos",
            vec![
                dated("Férias na praia.MP4", 900, 400),
                dir("Antigos", vec![dated("praia 2019.mkv", 800, 800)]),
            ],
        ),
        dir("Vídeos 2", vec![dated("Praia.mp4", 700, 10)]),
        dir("praia", vec![dated("foto da praia.jpg", 600, 100)]),
        file("Relatório.pdf", 500),
    ])
    .unwrap()
}

/// Nomes encontrados, do maior para o menor.
fn names(filter: &Filter) -> Vec<String> {
    let tree = disk();
    let now = Timestamp::from_unix(TODAY * DAY).unwrap();
    let found = search(&tree, filter, now, &Cancel::default()).unwrap();
    let hits = found.hits.iter();
    hits.map(|hit| String::from_utf8_lossy(tree.get(hit.id).unwrap().name()).into_owned())
        .collect()
}

fn named(name: &str) -> Filter {
    Filter {
        name: name.to_owned(),
        ..Filter::default()
    }
}

#[test]
fn every_word_must_appear_in_any_order() {
    assert_eq!(names(&named("PRAIA ferias")), ["Férias na praia.MP4"]);
    assert_eq!(names(&named("relatorio")), ["Relatório.pdf"]);
    assert_eq!(names(&named(".mp4")), ["Férias na praia.MP4", "Praia.mp4"]);
    assert!(names(&named("praia inverno")).is_empty());
}

#[test]
fn only_files_are_found() {
    // A pasta "praia" também tem o nome.
    assert_eq!(names(&named("praia")).len(), 4);
}

#[test]
fn an_empty_filter_accepts_every_file() {
    for name in ["", "   "] {
        assert!(named(name).is_empty());
        assert_eq!(names(&named(name)).len(), 5);
    }
}

#[test]
fn each_condition_alone() {
    let videos = Filter {
        kind: Some(FileKind::Video),
        ..Filter::default()
    };
    assert_eq!(names(&videos).len(), 3);
    let large = Filter {
        larger_than: Some(ByteSize::new(700)),
        ..Filter::default()
    };
    assert_eq!(names(&large), ["Férias na praia.MP4", "praia 2019.mkv"]);
    for filter in [videos, large] {
        assert!(!filter.is_empty());
    }
}

#[test]
fn age_leaves_out_what_has_no_date() {
    let aged = |age| Filter {
        age: Some(age),
        ..Filter::default()
    };
    let cases: [(AgeFilter, &[&str]); 5] = [
        (AgeFilter::Within(Age::Month), &["Praia.mp4"]),
        (AgeFilter::Within(Age::Older), &["praia 2019.mkv"]),
        (
            AgeFilter::OlderThan(99),
            &["Férias na praia.MP4", "praia 2019.mkv", "foto da praia.jpg"],
        ),
        (
            AgeFilter::OlderThan(100),
            &["Férias na praia.MP4", "praia 2019.mkv"],
        ),
        (AgeFilter::OlderThan(u32::MAX), &[]),
    ];
    for (age, expected) in cases {
        assert_eq!(names(&aged(age)), expected, "{age:?}");
        assert!(!aged(age).is_empty());
    }
}

#[test]
fn a_folder_includes_its_subfolders_and_nothing_else() {
    let folder = ItemPath::root().child("Vídeos".as_bytes());
    let inside = |folder: &ItemPath| Filter {
        folder: folder.clone(),
        ..Filter::default()
    };
    assert_eq!(
        names(&inside(&folder)),
        ["Férias na praia.MP4", "praia 2019.mkv"]
    );
    assert_eq!(
        names(&inside(&folder.child(b"Antigos"))),
        ["praia 2019.mkv"]
    );
    assert!(names(&inside(&folder.child(b"apagada"))).is_empty());
    assert!(!inside(&folder).is_empty());
}

#[test]
fn conditions_add_up() {
    let filter = Filter {
        name: "praia".to_owned(),
        kind: Some(FileKind::Video),
        larger_than: Some(ByteSize::new(750)),
        age: Some(AgeFilter::OlderThan(365)),
        folder: ItemPath::root()
            .child("Vídeos".as_bytes())
            .child(b"Antigos"),
    };
    assert_eq!(names(&filter), ["praia 2019.mkv"]);
}
