use super::Identities;
use crate::{batch::FileKey, hardlinks::HardLink, node::NodeId};
use proptest::prelude::*;
use std::collections::BTreeMap;

fn identities(keys: &[u128]) -> Identities {
    let mut identities = Identities::default();
    for (node, &key) in keys.iter().enumerate() {
        if key != 0 {
            identities.push(NodeId(node as u32), FileKey(key));
        }
    }
    identities
}

fn found(keys: &[u128], known: &[HardLink]) -> Vec<(u128, u32)> {
    let links = identities(keys).repeated(known);
    links
        .iter()
        .map(|link| (link.key().0, link.node().0))
        .collect()
}

#[test]
fn only_repeated_files_are_found() {
    assert_eq!(found(&[], &[]), []);
    assert_eq!(found(&[0, 5, 0, 6], &[]), []);
    assert_eq!(found(&[0, 6, 5, 0, 6], &[]), [(6, 1), (6, 4)]);
}

#[test]
fn both_halves_of_the_identity_count() {
    const HIGH: u128 = 1 << 64;
    let keys = [7, HIGH | 7, (2 * HIGH) | 7, HIGH | 7];
    assert_eq!(found(&keys, &[]), [(HIGH | 7, 1), (HIGH | 7, 3)]);
}

#[test]
fn one_more_name_of_a_known_file_is_found() {
    let known = [HardLink::new(FileKey(9), NodeId(1))];
    assert_eq!(found(&[0, 0, 9, 8], &known), [(9, 2)]);
}

proptest! {
    /// Com poucos valores há muitas repetições, e com muitos itens há muitos
    /// suspeitos falsos no mapa de bits.
    #[test]
    fn matches_a_simple_count(keys in prop::collection::vec(0_u128..400, 0..600)) {
        let mut names: BTreeMap<u128, Vec<u32>> = BTreeMap::new();
        for (node, &key) in keys.iter().enumerate() {
            names.entry(key).or_default().push(node as u32);
        }
        names.retain(|&key, nodes| key != 0 && nodes.len() > 1);
        let expected: Vec<_> = names
            .into_iter()
            .flat_map(|(key, nodes)| nodes.into_iter().map(move |node| (key, node)))
            .collect();
        prop_assert_eq!(found(&keys, &[]), expected);
    }
}
