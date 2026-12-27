use super::{Case, Change, Comparison, Pair, Row};
use hectare_core::Tree;
use hectare_testkit::nested::{self, Nested, dir, file};
use std::sync::{Arc, atomic::AtomicBool};

fn compare(before: &[Nested], after: &[Nested], case: Case) -> Comparison {
    let tree = |items| Arc::new(nested::tree(items).unwrap());
    Comparison::new(tree(before), tree(after), case, &AtomicBool::new(false)).unwrap()
}

fn root(comparison: &Comparison) -> Pair {
    comparison.root().item
}

/// Nome, mudança e diferença de cada linha.
fn rows<'a>(comparison: &'a Comparison, rows: &[Row]) -> Vec<(&'a str, Change, i64)> {
    rows.iter()
        .map(|row| {
            let name = comparison.entry(row.item).unwrap().name();
            (str::from_utf8(name).unwrap(), row.change, row.difference)
        })
        .collect()
}

#[test]
fn says_what_happened_to_each_file() {
    let comparison = compare(
        &[
            dir("jogos", vec![file("a", 100), file("b", 50), file("c", 7)]),
            file("igual", 9),
        ],
        &[
            file("igual", 9),
            dir("jogos", vec![file("c", 7), file("a", 130), file("b", 10)]),
            dir(
                "novos",
                vec![dir("dentro", vec![file("d", 500), file("e", 0)])],
            ),
        ],
        Case::Matters,
    );
    let expected = [
        ("d", Change::New, 500),
        ("b", Change::Shrank, -40),
        ("a", Change::Grew, 30),
        ("e", Change::New, 0),
    ];
    assert_eq!(rows(&comparison, comparison.files()), expected);
    assert_eq!(comparison.root().difference, 490);
    assert_eq!(comparison.count(Change::New).files, 2);
    assert_eq!(comparison.count(Change::New).difference, 500);
    assert_eq!(comparison.count(Change::Same).files, 0);
    let inside = comparison.children(root(&comparison));
    let expected = [
        ("novos", Change::New, 500),
        ("jogos", Change::Shrank, -10),
        ("igual", Change::Same, 0),
    ];
    assert_eq!(rows(&comparison, &inside), expected);
    let deeper = comparison.children(inside[0].item);
    assert_eq!(rows(&comparison, &deeper), [("dentro", Change::New, 500)]);
}

#[test]
fn a_file_that_became_a_folder_is_two_items() {
    let comparison = compare(
        &[file("x", 10)],
        &[dir("x", vec![file("dentro", 4)])],
        Case::Matters,
    );
    let inside = comparison.children(root(&comparison));
    let expected = [("x", Change::Gone, -10), ("x", Change::New, 4)];
    assert_eq!(rows(&comparison, &inside), expected);
    assert_eq!(comparison.root().difference, -6);
}

#[test]
fn case_follows_the_system() {
    let before = [dir("Fotos", vec![file("A.jpg", 10)])];
    let after = [dir("fotos", vec![file("a.JPG", 15)])];
    let windows = compare(&before, &after, Case::Ignored);
    assert_eq!(
        rows(&windows, windows.files()),
        [("a.JPG", Change::Grew, 5)]
    );
    let linux = compare(&before, &after, Case::Matters);
    let expected = [("a.JPG", Change::New, 15), ("A.jpg", Change::Gone, -10)];
    assert_eq!(rows(&linux, linux.files()), expected);
    assert_eq!(Case::of(b"C:\\"), Case::Ignored);
    assert_eq!(Case::of(b"/home"), Case::Matters);

    // Nomes iguais têm preferência sobre os que só diferem nas maiúsculas.
    let both = compare(
        &[file("a", 1), file("A", 2)],
        &[file("A", 2), file("a", 1)],
        Case::Ignored,
    );
    assert_eq!(both.files(), []);
}

#[test]
fn finds_what_happened_to_an_item_of_the_new_tree() {
    let comparison = compare(
        &[dir("a", vec![file("igual", 5), file("maior", 1)])],
        &[
            dir("a", vec![file("igual", 5), file("maior", 3)]),
            dir("b", vec![dir("c", vec![file("novo", 2)])]),
        ],
        Case::Matters,
    );
    let tree = Arc::clone(comparison.after());
    let find = |tree: &Tree, names: &[&str]| {
        names.iter().fold(tree.root().id(), |folder, name| {
            let mut children = tree.children(folder);
            let found = children.find(|child| child.name() == name.as_bytes());
            found.unwrap().id()
        })
    };
    for (names, change, difference) in [
        (&["a"][..], Change::Grew, 2),
        (&["a", "igual"], Change::Same, 0),
        (&["a", "maior"], Change::Grew, 2),
        (&["b"], Change::New, 2),
        (&["b", "c"], Change::New, 2),
        (&["b", "c", "novo"], Change::New, 2),
        (&[], Change::Grew, 4),
    ] {
        let row = comparison.of(find(&tree, names));
        assert_eq!(
            (row.change, row.difference),
            (change, difference),
            "{names:?}"
        );
    }
}

#[test]
fn a_cancelled_comparison_has_no_result() {
    let tree = Arc::new(nested::tree(&[file("a", 1)]).unwrap());
    let cancel = AtomicBool::new(true);
    assert!(Comparison::new(Arc::clone(&tree), tree, Case::Matters, &cancel).is_none());
}
