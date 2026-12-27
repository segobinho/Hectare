//! Descobre quais arquivos têm mais de um nome quando o sistema não diz.

use crate::{batch::FileKey, hardlinks::HardLink, node::NodeId, pages::Pages};

#[cfg(test)]
mod tests;

/// Identidade de cada item, na mesma posição dele na árvore.
///
/// Zero quer dizer "sem identidade". Cada parte só é guardada se alguma
/// identidade a usar. No NTFS a primeira basta, e o ReFS usa todas.
#[derive(Clone, Debug, Default)]
pub(crate) struct Identities {
    low: Pages<u32>,
    middle: Pages<u32>,
    high: Pages<u64>,
}

impl Identities {
    /// Guarda a identidade de `node`.
    pub(crate) fn set(&mut self, node: NodeId, key: FileKey) {
        put(&mut self.low, node, key.0 as u32);
        put(&mut self.middle, node, (key.0 >> 32) as u32);
        put(&mut self.high, node, (key.0 >> 64) as u64);
    }

    /// Identidade de `node`, se houver.
    pub(crate) fn get(&self, node: NodeId) -> Option<FileKey> {
        let index = node.index();
        let key = u128::from(self.low.get(index).copied().unwrap_or(0))
            | u128::from(self.middle.get(index).copied().unwrap_or(0)) << 32
            | u128::from(self.high.get(index).copied().unwrap_or(0)) << 64;
        (key != 0).then_some(FileKey(key))
    }

    /// Junta as identidades de `other`.
    pub(crate) fn extend(&mut self, other: Self) {
        if self.len() == 0 {
            *self = other;
            return;
        }
        for (node, key) in other.iter() {
            self.set(node, key);
        }
    }

    pub(crate) fn shrink(&mut self) {
        self.low.shrink();
        self.middle.shrink();
        self.high.shrink();
    }

    pub(crate) fn memory(&self) -> usize {
        self.low.memory() + self.middle.memory() + self.high.memory()
    }

    fn len(&self) -> usize {
        self.low.len().max(self.middle.len()).max(self.high.len())
    }

    /// Nomes dos arquivos que aparecem mais de uma vez, contando os que já
    /// estão em `known`. A lista sai em ordem de identidade.
    ///
    /// Um mapa de bits separa os suspeitos sem ordenar tudo. Dois arquivos
    /// podem cair no mesmo bit, então a decisão final compara a identidade
    /// inteira.
    pub(crate) fn repeated(&self, known: &[HardLink]) -> Vec<HardLink> {
        if self.len() == 0 {
            return Vec::new();
        }
        let mut marks = Marks::new(self.len() + known.len());
        for link in known {
            marks.add(link.key());
        }
        for (_, key) in self.iter() {
            marks.add(key);
        }
        let suspects = self.iter().filter(|&(_, key)| marks.is_repeated(key));
        let mut links: Vec<_> = suspects
            .map(|(node, key)| HardLink::new(key, node))
            .collect();
        links.sort_unstable();
        let mut known: Vec<_> = known.iter().map(HardLink::key).collect();
        known.sort_unstable();
        let mut found = Vec::new();
        for names in links.chunk_by(|a, b| a.key() == b.key()) {
            if names.len() > 1 || known.binary_search(&names[0].key()).is_ok() {
                found.extend_from_slice(names);
            }
        }
        found
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (NodeId, FileKey)> {
        // Cabe: a posição de um item tem 32 bits.
        let nodes = (0..self.len() as u32).map(NodeId);
        nodes.filter_map(|node| Some((node, self.get(node)?)))
    }
}

/// Guarda um valor em uma posição. Zero não ocupa espaço no fim da lista.
fn put<T: Copy + Default + PartialEq>(pages: &mut Pages<T>, node: NodeId, value: T) {
    if value == T::default() && node.index() >= pages.len() {
        return;
    }
    pages.grow(node.index() + 1, T::default());
    pages[node.index()] = value;
}

/// Mapa que lembra se cada identidade apareceu uma ou mais vezes.
struct Marks {
    seen: Vec<u64>,
    again: Vec<u64>,
    shift: u32,
}

impl Marks {
    fn new(keys: usize) -> Self {
        // De 4 a 8 bits por identidade, em cada mapa.
        let bits = (keys * 4).next_power_of_two().max(64);
        Self {
            seen: vec![0; bits / 64],
            again: vec![0; bits / 64],
            shift: 64 - bits.trailing_zeros(),
        }
    }

    fn add(&mut self, key: FileKey) {
        let (word, bit) = self.place(key);
        self.again[word] |= self.seen[word] & bit;
        self.seen[word] |= bit;
    }

    fn is_repeated(&self, key: FileKey) -> bool {
        let (word, bit) = self.place(key);
        self.again[word] & bit != 0
    }

    /// Espalha a identidade pelo mapa com uma multiplicação.
    fn place(&self, key: FileKey) -> (usize, u64) {
        let mixed = (key.0 as u64) ^ ((key.0 >> 64) as u64).rotate_left(32);
        let position = mixed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> self.shift;
        ((position / 64) as usize, 1 << (position % 64))
    }
}
