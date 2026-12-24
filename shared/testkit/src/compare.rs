//! Põe a árvore do `hectare-core` no formato da referência.

use crate::reference::{Model, Path, Totals};
use hectare_core::{ByteSize, Completeness, EntryKind, Tree};
use std::collections::BTreeMap;

/// Resultado de cada item, pelo caminho, no formato da referência.
///
/// # Panics
///
/// Se dois itens tiverem o mesmo caminho.
#[must_use]
pub fn totals(tree: &Tree) -> BTreeMap<Path, Totals> {
    let mut found = BTreeMap::new();
    let mut pending = vec![(tree.root(), Path::new())];
    while let Some((entry, path)) = pending.pop() {
        for child in tree.children(entry.id()) {
            let mut path = path.clone();
            path.push(child.name().to_vec());
            pending.push((child, path));
        }
        let total = Totals {
            disk: entry.disk().bytes().into(),
            logical: entry.logical().bytes().into(),
            files: entry.file_count(),
            dirs: entry.dir_count(),
            modified: entry.modified().map_or(0, |time| time.unix() as u32),
            shared: entry.is_shared(),
            partial: entry.completeness() == Completeness::Partial,
            // Na consulta, a própria pasta tem prioridade sobre as de baixo.
            partial_below: entry.completeness() == Completeness::PartialBelow,
        };
        assert!(found.insert(path, total).is_none(), "caminho repetido");
    }
    found
}

/// Resultado esperado, com a mesma prioridade usada em [`totals`].
#[must_use]
pub fn expected(model: &Model) -> BTreeMap<Path, Totals> {
    let mut totals = model.totals();
    for total in totals.values_mut() {
        total.partial_below &= !total.partial;
    }
    totals
}

/// Confere as regras do modelo que não dependem da referência.
///
/// # Panics
///
/// Se alguma regra não valer.
pub fn check_rules(tree: &Tree) {
    let mut reachable = 1;
    let mut pending = vec![tree.root().id()];
    while let Some(dir) = pending.pop() {
        let Some(parent) = tree.get(dir) else {
            panic!("a pasta sumiu da árvore");
        };
        let children: Vec<_> = tree.children(dir).collect();
        reachable += children.len();
        for child in &children {
            assert_eq!(child.parent(), Some(dir));
            assert!(child.id() > dir, "a pasta-mãe vem antes dos filhos");
            if child.kind() == EntryKind::Dir {
                pending.push(child.id());
            }
        }
        let sum = |sizes: Vec<ByteSize>| ByteSize::checked_sum(sizes);
        assert_eq!(
            Some(parent.disk()),
            sum(children.iter().map(|c| c.disk()).collect())
        );
        assert_eq!(
            Some(parent.logical()),
            sum(children.iter().map(|c| c.logical()).collect())
        );
        let partial = children
            .iter()
            .any(|c| c.completeness() != Completeness::Complete);
        assert!(!partial || parent.completeness() != Completeness::Complete);
    }
    let memory = tree.memory();
    assert_eq!(reachable, memory.slots - memory.empty_slots);
}
