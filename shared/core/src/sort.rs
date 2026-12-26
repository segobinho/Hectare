//! Ordem do conteúdo de uma pasta.

use crate::{Entry, NodeId, Timestamp, Tree};
use std::cmp::Ordering;

#[cfg(test)]
mod tests;

/// O que decide a ordem.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SortKey {
    /// Espaço ocupado no disco.
    Disk,
    /// Tamanho do conteúdo.
    Logical,
    /// Nome, sem diferenciar maiúsculas nas letras sem acento.
    Name,
    /// Data. Itens sem data contam como os mais antigos.
    Modified,
    /// Total de arquivos e pastas dentro do item.
    Items,
}

/// Sentido da ordem.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Do menor para o maior.
    Ascending,
    /// Do maior para o menor.
    Descending,
}

impl Tree {
    /// Conteúdo de uma pasta em ordem.
    ///
    /// Empates seguem o nome, sempre do menor para o maior, para que a lista
    /// não mude de uma varredura para outra.
    #[must_use]
    pub fn sorted_children(
        &self,
        id: NodeId,
        key: SortKey,
        direction: Direction,
    ) -> Vec<Entry<'_>> {
        let ignore_case = key == SortKey::Name;
        let shared = shared_start(self.children(id).map(|entry| entry.name()), ignore_case);
        // Comparar nomes é caro, porque cada um está em outro ponto da memória.
        // Um resumo ao lado do item resolve quase todas as comparações.
        let mut entries: Vec<_> = self
            .children(id)
            .map(|entry| (Summary::new(&entry, key, direction, shared), entry))
            .collect();
        entries.sort_unstable_by(|(short_a, a), (short_b, b)| {
            short_a
                .cmp(short_b)
                .then_with(|| match direction {
                    Direction::Ascending => compare(a, b, key),
                    Direction::Descending => compare(a, b, key).reverse(),
                })
                .then_with(|| a.name().cmp(b.name()))
                .then_with(|| a.id().cmp(&b.id()))
        });
        entries.into_iter().map(|(_, entry)| entry).collect()
    }
}

/// O que decide a maioria das comparações: o valor e o começo do nome. Quando
/// dois são iguais, vale a comparação completa.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Summary(u64, u64);

impl Summary {
    /// `shared` é quantos bytes do nome são iguais em toda a pasta.
    fn new(entry: &Entry<'_>, key: SortKey, direction: Direction, shared: usize) -> Self {
        let name = entry.name().get(shared..).unwrap_or_default();
        let turn = |value: u64| match direction {
            Direction::Ascending => value,
            Direction::Descending => !value,
        };
        let value = match key {
            SortKey::Name => {
                let next = name.get(8..).unwrap_or_default();
                let part = |name| start_of(name, |byte| byte.to_ascii_lowercase());
                return Self(turn(part(name)), turn(part(next)));
            }
            SortKey::Disk => entry.disk().bytes(),
            SortKey::Logical => entry.logical().bytes(),
            SortKey::Modified => Timestamp::raw(entry.modified()).into(),
            SortKey::Items => items(entry),
        };
        Self(turn(value), start_of(name, |byte| byte))
    }
}

/// Os 8 primeiros bytes como um número que segue a mesma ordem.
fn start_of(name: &[u8], change: impl Fn(u8) -> u8) -> u64 {
    let mut bytes = [0; 8];
    for (to, from) in bytes.iter_mut().zip(name) {
        *to = change(*from);
    }
    u64::from_be_bytes(bytes)
}

/// Quantos bytes iniciais são iguais em todos os nomes.
fn shared_start<'a>(mut names: impl Iterator<Item = &'a [u8]>, ignore_case: bool) -> usize {
    let Some(first) = names.next() else {
        return 0;
    };
    names.fold(first.len(), |shared, name| {
        let pairs = first[..shared].iter().zip(name);
        pairs
            .take_while(|(a, b)| a == b || ignore_case && a.eq_ignore_ascii_case(b))
            .count()
    })
}

/// Cabe em 64 bits: cada parcela tem 32.
fn items(entry: &Entry<'_>) -> u64 {
    u64::from(entry.file_count()) + u64::from(entry.dir_count())
}

fn compare(a: &Entry<'_>, b: &Entry<'_>, key: SortKey) -> Ordering {
    match key {
        SortKey::Disk => a.disk().cmp(&b.disk()),
        SortKey::Logical => a.logical().cmp(&b.logical()),
        SortKey::Name => compare_names(a.name(), b.name()),
        SortKey::Modified => a.modified().cmp(&b.modified()),
        SortKey::Items => items(a).cmp(&items(b)),
    }
}

/// Compara dois nomes sem diferenciar maiúsculas nas letras sem acento.
#[must_use]
pub fn compare_names(a: &[u8], b: &[u8]) -> Ordering {
    a.iter()
        .map(u8::to_ascii_lowercase)
        .cmp(b.iter().map(u8::to_ascii_lowercase))
        .then_with(|| a.cmp(b))
}
