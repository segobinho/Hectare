//! Compara a árvore com a soma de referência em árvores aleatórias.

#![allow(
    clippy::unwrap_used,
    reason = "o Clippy só reconhece como teste as funções com `#[test]`"
)]

mod common;

use common::{Keys, build, deliver};
use hectare_core::{NodeId, Tree, TreeError};
use hectare_testkit::{
    compare::{check_rules, expected, totals},
    generator::{Change, Random, changes, model},
    reference::{Content, Model, Path},
};
use proptest::prelude::*;

fn find(tree: &Tree, path: &Path) -> NodeId {
    let mut current = tree.root().id();
    for name in path {
        let child = tree.children(current).find(|child| child.name() == name);
        current = child.unwrap().id();
    }
    current
}

/// Aplica a mudança nas duas árvores.
fn apply(tree: Tree, model: &mut Model, change: &Change, random: &mut Random) -> Tree {
    match change {
        Change::Remove(at) => {
            let items: Vec<_> = model.live().collect();
            let target = *at.get(&items);
            let id = find(&tree, &model.path(target));
            let mut builder = tree.edit();
            if target == 0 {
                assert_eq!(builder.remove(id), Err(TreeError::RootRemoval));
            } else {
                builder.remove(id).unwrap();
                model.remove(target);
            }
            builder.finish().unwrap()
        }
        Change::Replace(at, new) => {
            let is_dir = |&index: &usize| {
                model
                    .get(index)
                    .is_some_and(|node| matches!(node.content, Content::Dir(_)))
            };
            let dirs: Vec<_> = model.live().filter(is_dir).collect();
            let target = *at.get(&dirs);
            let id = find(&tree, &model.path(target));
            let mut builder = tree.edit();
            let dir = builder.reread(id).unwrap();
            deliver(&mut builder, new, 0, dir, random, Keys::Shared);
            model.replace(target, new);
            builder.finish().unwrap()
        }
    }
}

proptest! {
    #[test]
    fn totals_match_the_reference(model in model(80), seed: u64) {
        for keys in [Keys::Shared, Keys::Unsure] {
            let tree = build(&model, &mut Random::new(seed), keys);
            check_rules(&tree);
            prop_assert_eq!(totals(&tree), expected(&model));
        }
    }

    #[test]
    fn batch_order_does_not_change_the_result(model in model(80), a: u64, b: u64) {
        let first = build(&model, &mut Random::new(a), Keys::Shared);
        let second = build(&model, &mut Random::new(b), Keys::Unsure);
        prop_assert_eq!(totals(&first), totals(&second));
    }

    #[test]
    fn changes_match_building_from_scratch(
        model in model(40),
        changes in changes(6, 10),
        seed: u64,
    ) {
        let (mut model, mut random) = (model, Random::new(seed));
        let mut tree = build(&model, &mut random, Keys::Shared);
        for change in &changes {
            tree = apply(tree, &mut model, change, &mut random);
            check_rules(&tree);
            prop_assert_eq!(totals(&tree), expected(&model));
        }
        prop_assert_eq!(totals(&tree), totals(&build(&model, &mut random, Keys::Shared)));
    }
}
