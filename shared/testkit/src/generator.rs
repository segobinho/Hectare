//! Árvores aleatórias pequenas, para os testes de propriedades.

use crate::reference::{Content, Leaf, LeafKind, Model, Node, Reading};
use proptest::{collection::vec, option::weighted, prelude::*, sample::Index};
use std::collections::BTreeSet;

#[cfg(test)]
mod tests;

/// Uma alteração em uma árvore pronta. O alvo é sorteado entre os itens que
/// existirem na hora.
#[derive(Clone, Debug)]
pub enum Change {
    /// Remover um item.
    Remove(Index),
    /// Trocar o conteúdo de uma pasta.
    Replace(Index, Model),
}

/// Árvore com até `max_items` itens além da raiz.
///
/// Os nomes são curtos e tirados de poucas letras, para que haja empates,
/// pontos, maiúsculas e bytes que não são UTF-8. As identidades são poucas,
/// para que muitos arquivos tenham vários nomes.
pub fn model(max_items: usize) -> impl Strategy<Value = Model> {
    (
        reading(),
        vec((any::<Index>(), name(), content()), 0..=max_items),
    )
        .prop_map(|(root, items)| {
            let mut model = Model::new(root);
            let mut open = Vec::new();
            open.extend((root != Reading::Never).then_some(0));
            let mut used = BTreeSet::new();
            for (parent, mut name, content) in items {
                if open.is_empty() {
                    break;
                }
                let parent = *parent.get(&open);
                while !used.insert((parent, name.clone())) {
                    name.push(b'~');
                }
                let readable =
                    matches!(content, Content::Dir(reading) if reading != Reading::Never);
                let index = model.push(Node::new(parent, name, content));
                open.extend(readable.then_some(index));
            }
            model
        })
}

/// Sequência de alterações.
pub fn changes(max_changes: usize, max_items: usize) -> impl Strategy<Value = Vec<Change>> {
    let change = prop_oneof![
        any::<Index>().prop_map(Change::Remove),
        (any::<Index>(), model(max_items)).prop_map(|(at, new)| Change::Replace(at, new)),
    ];
    vec(change, 0..=max_changes)
}

fn reading() -> impl Strategy<Value = Reading> {
    prop_oneof![
        8 => Just(Reading::Full),
        1 => Just(Reading::Partial),
        1 => Just(Reading::Never),
    ]
}

fn name() -> impl Strategy<Value = Vec<u8>> {
    let byte = prop::sample::select(&[b'a', b'b', b'A', b'.', b' ', b'\n', 0xC3, 0xFF][..]);
    vec(byte, 1..6)
}

fn content() -> impl Strategy<Value = Content> {
    prop_oneof![
        2 => reading().prop_map(Content::Dir),
        5 => leaf().prop_map(Content::Leaf),
    ]
}

fn leaf() -> impl Strategy<Value = Leaf> {
    // Até 2^56, a soma de 256 itens cabe em 64 bits.
    let size = || (any::<u64>(), 8..64_u32).prop_map(|(value, shift)| value >> shift);
    let kind = prop_oneof![
        8 => Just(LeafKind::File),
        1 => Just(LeafKind::Link),
        1 => Just(LeafKind::Other),
    ];
    let date = prop_oneof![1 => Just(0), 4 => any::<u32>()];
    (kind, size(), size(), date, weighted(0.3, 0..4_u128)).prop_map(
        |(kind, disk, logical, modified, key)| {
            let sized = kind != LeafKind::Other;
            Leaf {
                kind,
                disk: if sized { disk } else { 0 },
                logical: if sized { logical } else { 0 },
                modified,
                // Distingue as duas metades de 64 bits da identidade.
                key: key.map(|key| ((key / 2) << 64) | (key % 2 + 1)),
            }
        },
    )
}

/// Embaralha uma lista, sempre do mesmo jeito para a mesma semente.
pub fn shuffle<T>(items: &mut [T], random: &mut Random) {
    for last in (1..items.len()).rev() {
        items.swap(last, random.below(last + 1));
    }
}

/// Números pseudoaleatórios repetíveis (xorshift). Não serve para segurança.
#[derive(Clone, Debug)]
pub struct Random(u64);

impl Random {
    /// Começa uma sequência.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        // Espalha sementes vizinhas. O xorshift não pode começar em zero.
        let state = seed.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        Self(if state == 0 { 1 } else { state })
    }

    /// Próximo número.
    pub const fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// Número de zero até `limit`, sem incluí-lo.
    ///
    /// # Panics
    ///
    /// Se `limit` for zero.
    pub const fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit as u64) as usize
    }
}
