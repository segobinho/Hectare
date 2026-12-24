//! Descobre quais arquivos têm mais de um nome quando o sistema não diz.

use crate::{batch::FileKey, hardlinks::HardLink, node::NodeId, pages::Pages};

#[cfg(test)]
mod tests;

/// Identidade de cada item, na mesma posição dele na árvore. Só existe durante
/// a construção.
///
/// Zero quer dizer "sem identidade". A metade alta só é guardada se alguma for
/// usada, como no ReFS. No NTFS ela é sempre zero.
#[derive(Clone, Debug, Default)]
pub(crate) struct Identities {
    low: Pages<u64>,
    high: Pages<u64>,
}

impl Identities {
    /// Guarda a identidade de `node`, que precisa ser o maior até agora.
    pub(crate) fn push(&mut self, node: NodeId, key: FileKey) {
        self.low.grow(node.index(), 0);
        self.low.push(key.0 as u64);
        let high = (key.0 >> 64) as u64;
        if high != 0 || self.high.len() > 0 {
            self.high.grow(node.index(), 0);
            self.high.push(high);
        }
    }

    /// Nomes dos arquivos que aparecem mais de uma vez, contando os que já
    /// estão em `known`. A lista sai em ordem de identidade.
    ///
    /// Um mapa de bits separa os suspeitos sem ordenar tudo. Dois arquivos
    /// podem cair no mesmo bit, então a decisão final compara a identidade
    /// inteira.
    pub(crate) fn repeated(&self, known: &[HardLink]) -> Vec<HardLink> {
        if self.low.len() == 0 {
            return Vec::new();
        }
        let mut marks = Marks::new(self.low.len() + known.len());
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

    fn iter(&self) -> impl Iterator<Item = (NodeId, FileKey)> {
        let keys = self.low.iter().enumerate().map(|(index, &low)| {
            let high = self.high.get(index).copied().unwrap_or(0);
            let key = FileKey(u128::from(high) << 64 | u128::from(low));
            // Cabe: a posição de um item tem 32 bits.
            (NodeId(index as u32), key)
        });
        keys.filter(|(_, key)| key.0 != 0)
    }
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
