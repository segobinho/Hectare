use super::{Random, model, shuffle};
use crate::reference::{Content, Reading};
use proptest::prelude::*;
use std::collections::BTreeSet;

#[test]
fn shuffle_keeps_every_item() {
    let mut items: Vec<_> = (0..100).collect();
    shuffle(&mut items, &mut Random::new(7));
    assert!(!items.is_sorted());
    items.sort_unstable();
    assert!(items.into_iter().eq(0..100));
}

proptest! {
    #[test]
    fn generated_trees_are_valid(model in model(60)) {
        let mut paths = BTreeSet::new();
        for index in model.live() {
            prop_assert!(paths.insert(model.path(index)), "caminho repetido");
            let node = model.get(index).unwrap();
            if index != 0 {
                prop_assert!(node.parent < index);
                let parent = &model.get(node.parent).unwrap().content;
                prop_assert!(matches!(parent, Content::Dir(reading) if *reading != Reading::Never));
            }
        }
    }
}
