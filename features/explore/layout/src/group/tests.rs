use super::group;
use crate::Measure;
use hectare_testkit::nested::{self, Nested, file};
use proptest::prelude::*;

fn names(items: &[Nested], min: f64, room: usize) -> (Vec<String>, u64, u32) {
    let tree = nested::tree(items).unwrap();
    let group = group(&tree, tree.root().id(), Measure::Disk, min, room);
    let names = group.visible.iter();
    let names = names.map(|entry| String::from_utf8_lossy(entry.name()).into_owned());
    (names.collect(), group.smaller, group.hidden)
}

#[test]
fn separates_small_items_and_ignores_empty_ones() {
    let items = [
        file("a", 3),
        file("b", 10),
        file("c", 0),
        file("d", 4),
        file("e", 5),
    ];
    let expected = (vec!["b".into(), "e".into()], 7, 2);
    assert_eq!(names(&items, 5.0, 100), expected);
}

#[test]
fn ties_follow_the_name() {
    let items = [file("c", 5), file("a", 5), file("b", 5), file("d", 9)];
    assert_eq!(names(&items, 0.0, 4).0, ["d", "a", "b", "c"]);
    // Três lugares: dois itens e a soma dos outros.
    assert_eq!(names(&items, 0.0, 3), (vec!["d".into(), "a".into()], 10, 2));
}

proptest! {
    #[test]
    fn never_loses_bytes_or_exceeds_the_room(
        sizes in prop::collection::vec(0..100_u64, 0..50),
        min in 0.0..100.0,
        room in 2..60_usize,
    ) {
        let items: Vec<_> = sizes.iter().enumerate()
            .map(|(index, &size)| file(&format!("{index:02}"), size)).collect();
        let tree = nested::tree(&items).unwrap();
        let group = group(&tree, tree.root().id(), Measure::Disk, min, room);
        let shown: Vec<u64> = group.visible.iter().map(|entry| entry.disk().bytes()).collect();
        prop_assert!(shown.is_sorted_by(|a, b| a >= b));
        prop_assert!(shown.len() + usize::from(group.hidden > 0) <= room);
        prop_assert_eq!(shown.iter().sum::<u64>() + group.smaller, sizes.iter().sum::<u64>());

        // Nada escondido é maior que o visível, nem deixa um lugar vazio.
        let mut sizes: Vec<u64> = sizes.into_iter().filter(|&size| size > 0).collect();
        sizes.sort_unstable_by(|a, b| b.cmp(a));
        prop_assert_eq!(&sizes[..shown.len()], &shown[..]);
        let wanted = sizes.iter().filter(|&&size| size as f64 >= min).count();
        prop_assert!(shown.len() == wanted || shown.len() + 1 == room);
    }
}
