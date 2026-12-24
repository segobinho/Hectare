use super::{LargeItem, LargeTree};

fn generate(seed: u64) -> (LargeTree, Vec<(usize, Vec<u8>, LargeItem)>) {
    let mut tree = LargeTree::new(5_000, seed);
    let mut items = Vec::new();
    let mut inside = Vec::new();
    while let Some(dir) = tree.next_dir(|name, item| inside.push((name.to_vec(), item))) {
        items.extend(inside.drain(..).map(|(name, item)| (dir, name, item)));
    }
    (tree, items)
}

#[test]
fn generates_the_requested_number_of_items() {
    let (tree, items) = generate(1);
    assert_eq!(items.len(), 5_000);
    assert_eq!(tree.totals().files + tree.totals().dirs, 5_000);
}

#[test]
fn names_have_18_bytes() {
    let (_, items) = generate(2);
    assert!(items.iter().all(|(_, name, _)| name.len() == 18));
}

#[test]
fn totals_match_the_items() {
    let (tree, items) = generate(3);
    let disk: u64 = items.iter().map(|(_, _, item)| item.disk).sum();
    let logical: u64 = items.iter().map(|(_, _, item)| item.logical).sum();
    assert_eq!((tree.totals().disk, tree.totals().logical), (disk, logical));
}

#[test]
fn same_seed_gives_the_same_tree() {
    let names = |seed| {
        generate(seed)
            .1
            .into_iter()
            .map(|(dir, name, _)| (dir, name))
    };
    assert!(names(4).eq(names(4)));
    assert!(!names(4).eq(names(5)));
}
