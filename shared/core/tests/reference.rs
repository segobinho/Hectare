//! Compara a árvore com a soma de referência em árvores aleatórias.

#![allow(
    clippy::unwrap_used,
    reason = "o Clippy só reconhece como teste as funções com `#[test]`"
)]

mod common;

use common::{Keys, build, deliver};
use hectare_core::{ItemPath, NodeId, Patch, Tree, TreeError};
use hectare_testkit::{
    compare::{check_rules, expected, totals},
    generator::{Change, Random, changes, model},
    reference::{Content, Leaf, LeafKind, Model, Node, Path, Reading},
};
use proptest::{collection::vec, prelude::*, sample::Index};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroUsize,
};

fn find(tree: &Tree, path: &Path) -> NodeId {
    let mut current = tree.root().id();
    for name in path {
        let child = tree.children(current).find(|child| child.name() == name);
        current = child.unwrap().id();
    }
    current
}

/// Os itens de todas as partes, comparados com os achados pasta por pasta.
fn check_parts(tree: &Tree, size: usize) {
    let (mut walked, mut next) = (vec![tree.root().id()], 0);
    while let Some(&folder) = walked.get(next) {
        walked.extend(tree.children(folder).map(|entry| entry.id()));
        next += 1;
    }
    walked.sort_unstable();
    let parts = tree.parts(NonZeroUsize::new(size).unwrap()).flatten();
    assert_eq!(parts.map(|entry| entry.id()).collect::<Vec<_>>(), walked);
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
            let dirs: Vec<_> = model.live().filter(|&item| is_dir(model, item)).collect();
            let target = *at.get(&dirs);
            let id = find(&tree, &model.path(target));
            let mut patch = Patch::new(&tree, &[id]).unwrap();
            let dir = patch.dirs().next().unwrap();
            deliver(patch.builder(), new, (0, dir), 0, random, Keys::Shared);
            // Sem conteúdo novo, a pasta fica como estava.
            if !matches!(new.get(0).unwrap().content, Content::Dir(Reading::Never)) {
                model.replace(target, new);
            }
            patch.apply(&tree).unwrap().finish().unwrap()
        }
    }
}

fn is_dir(model: &Model, index: usize) -> bool {
    let node = model.get(index);
    node.is_some_and(|node| matches!(node.content, Content::Dir(_)))
}

/// Muda o conteúdo de algumas pastas, sem mexer nas subpastas que continuam
/// nelas. Devolve a árvore atualizada.
fn refresh(
    tree: &Tree,
    model: &mut Model,
    chosen: &[Index],
    new: &Model,
    random: &mut Random,
    keys: Keys,
) -> Tree {
    let known = model.live().last().unwrap() + 1;
    let dirs: Vec<_> = model.live().filter(|&item| is_dir(model, item)).collect();
    let chosen: BTreeSet<_> = chosen.iter().map(|at| *at.get(&dirs)).collect();
    let ids: Vec<_> = chosen
        .iter()
        .map(|&index| find(tree, &model.path(index)))
        .collect();
    for &folder in &chosen {
        if model.get(folder).is_none() {
            continue;
        }
        let children: Vec<_> = model.children(folder).collect();
        for child in children {
            if random.below(3) == 0 {
                model.remove(child);
            }
        }
        let names: BTreeSet<_> = model
            .children(folder)
            .map(|child| model.get(child).unwrap().name.clone())
            .collect();
        let mut moved = BTreeMap::from([(0, folder)]);
        for index in new.live().skip(1) {
            let mut node = new.get(index).unwrap().clone();
            let Some(&parent) = moved.get(&node.parent) else {
                continue;
            };
            if parent != folder || !names.contains(&node.name) {
                node.parent = parent;
                moved.insert(index, model.push(node));
            }
        }
        let partial = random.below(2) == 0;
        let reading = if partial {
            Reading::Partial
        } else {
            Reading::Full
        };
        model.set_reading(folder, reading);
    }
    let mut patch = Patch::new(tree, &ids).unwrap();
    let numbers: Vec<_> = patch.dirs().collect();
    for (&folder, dir) in chosen.iter().zip(numbers) {
        if model.get(folder).is_some() {
            deliver(patch.builder(), model, (folder, dir), known, random, keys);
        }
    }
    patch.apply(tree).unwrap().finish().unwrap()
}

/// Dá o mesmo tipo e tamanho a todos os nomes de um arquivo, como em um disco real.
fn with_equal_names(model: &Model) -> Model {
    let mut equal = Model::new(Reading::Full);
    for node in (1..).map_while(|index| model.get(index)) {
        let mut node = node.clone();
        if let Content::Leaf(leaf) = &mut node.content
            && let Some(key) = leaf.key
        {
            leaf.kind = LeafKind::File;
            leaf.disk = (key % 1000) as u64 + 1;
        }
        equal.push(node);
    }
    equal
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
        part in 1..50_usize,
    ) {
        let (mut model, mut random) = (model, Random::new(seed));
        let mut tree = build(&model, &mut random, Keys::Shared);
        for change in &changes {
            tree = apply(tree, &mut model, change, &mut random);
            check_rules(&tree);
            check_parts(&tree, part);
            prop_assert_eq!(totals(&tree), expected(&model));
        }
        prop_assert_eq!(totals(&tree), totals(&build(&model, &mut random, Keys::Shared)));
    }

    /// Reler pastas dá o mesmo que construir tudo de novo, sem deixar posições
    /// vazias.
    #[test]
    fn refreshed_folders_match_building_from_scratch(
        model in model(40),
        steps in vec((vec(any::<Index>(), 1..5), model(8)), 1..6),
        seed: u64,
    ) {
        for keys in [Keys::Shared, Keys::Unsure] {
            let (mut model, mut random) = (model.clone(), Random::new(seed));
            let mut tree = build(&model, &mut random, keys);
            for (chosen, new) in &steps {
                tree = refresh(&tree, &mut model, chosen, new, &mut random, keys);
                check_rules(&tree);
                prop_assert_eq!(tree.memory().empty_slots, 0);
                prop_assert_eq!(totals(&tree), expected(&model));
            }
            prop_assert_eq!(totals(&tree), totals(&build(&model, &mut random, keys)));
        }
    }

    #[test]
    fn the_space_freed_is_the_space_that_disappears(
        model in model(60),
        chosen in vec(any::<Index>(), 0..8),
        seed: u64,
    ) {
        let model = with_equal_names(&model);
        let tree = build(&model, &mut Random::new(seed), Keys::Shared);
        let live: Vec<_> = model.live().filter(|&index| index != 0).collect();
        // Sem usar `prop_assume!`, que tem um limite de casos recusados.
        if live.is_empty() {
            return Ok(());
        }
        let paths: Vec<_> = chosen.iter().map(|at| model.path(*at.get(&live))).collect();
        let ids: Vec<_> = paths.iter().map(|path| find(&tree, path)).collect();
        let items: Vec<_> = ids.iter().map(|&id| tree.item_path(id).unwrap()).collect();

        let found: BTreeSet<_> = tree.find_all(&items).into_iter().collect();
        prop_assert_eq!(found, ids.iter().copied().collect());
        let after = tree.without(&items).unwrap();
        check_rules(&after);
        prop_assert!(ids.iter().all(|&id| after.get(id).is_none()));
        let freed = tree.freed_by(&ids).bytes();
        prop_assert_eq!(tree.root().disk().bytes() - freed, after.root().disk().bytes());
    }
}

#[test]
fn names_are_counted_and_the_root_never_leaves() {
    let leaf = |key| {
        Content::Leaf(Leaf {
            kind: LeafKind::File,
            disk: 5,
            logical: 5,
            modified: 0,
            key,
        })
    };
    let mut model = Model::new(Reading::Full);
    for (name, key) in [(b"a", Some(7)), (b"b", Some(7)), (b"c", None)] {
        model.push(Node::new(0, name.to_vec(), leaf(key)));
    }
    let tree = build(&model, &mut Random::new(1), Keys::Shared);
    let ids: Vec<_> = tree
        .children(tree.root().id())
        .map(|item| item.id())
        .collect();
    let counts = tree.name_counts(&ids);
    assert_eq!((counts.len(), counts.values().sum::<usize>()), (2, 4));
    let root = [ItemPath::root()];
    assert!(matches!(tree.without(&root), Err(TreeError::RootRemoval)));
    let missing = [ItemPath::root().child(b"nada").child(b"x")];
    assert_eq!(tree.find_all(&missing), []);
}
