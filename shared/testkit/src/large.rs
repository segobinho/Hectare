//! Árvores grandes, geradas pasta por pasta para não ocupar memória.

use crate::generator::Random;

#[cfg(test)]
mod tests;

/// Um item de uma pasta gerada.
#[derive(Clone, Copy, Debug)]
pub struct LargeItem {
    /// Número da pasta, se for uma. A raiz é a pasta zero.
    pub dir: Option<usize>,
    /// Espaço no disco. É zero em pastas.
    pub disk: u64,
    /// Tamanho do conteúdo. É zero em pastas.
    pub logical: u64,
}

/// Totais do que já foi gerado, sem contar a raiz.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LargeTotals {
    /// Espaço no disco.
    pub disk: u64,
    /// Tamanho do conteúdo.
    pub logical: u64,
    /// Arquivos.
    pub files: usize,
    /// Pastas.
    pub dirs: usize,
}

/// Gera uma árvore parecida com a de um disco: cerca de um item em dez é uma
/// pasta, e os nomes têm 18 bytes.
///
/// A próxima pasta é sorteada entre as que faltam, como acontece quando várias
/// threads varrem ao mesmo tempo.
#[derive(Clone, Debug)]
pub struct LargeTree {
    random: Random,
    pending: Vec<usize>,
    remaining: usize,
    totals: LargeTotals,
}

impl LargeTree {
    /// Prepara uma árvore com `items` itens, sem contar a raiz.
    #[must_use]
    pub fn new(items: usize, seed: u64) -> Self {
        Self {
            random: Random::new(seed),
            pending: vec![0],
            remaining: items,
            totals: LargeTotals::default(),
        }
    }

    /// Gera uma pasta. Chama `visit` com o nome de cada item e devolve o número
    /// da pasta, ou `None` quando todas já saíram.
    pub fn next_dir(&mut self, mut visit: impl FnMut(&[u8], LargeItem)) -> Option<usize> {
        if self.pending.is_empty() {
            return None;
        }
        let at = self.random.below(self.pending.len());
        let dir = self.pending.swap_remove(at);
        let count = (1 + self.random.below(20)).min(self.remaining);
        self.remaining -= count;
        for index in 0..count {
            // A primeira é sempre pasta, para que nunca faltem pastas.
            if index == 0 || self.random.below(20) == 0 {
                self.totals.dirs += 1;
                self.pending.push(self.totals.dirs);
                let name = format!("pasta-{:012}", self.totals.dirs);
                visit(
                    name.as_bytes(),
                    LargeItem {
                        dir: Some(self.totals.dirs),
                        disk: 0,
                        logical: 0,
                    },
                );
            } else {
                let logical = self.random.next() >> 40;
                let item = LargeItem {
                    dir: None,
                    disk: logical.next_multiple_of(4096),
                    logical,
                };
                self.totals.files += 1;
                self.totals.disk += item.disk;
                self.totals.logical += item.logical;
                let kind = ["txt", "jpg", "dll", "mp4"][self.random.below(4)];
                visit(
                    format!("arq-{:010}.{kind}", self.totals.files).as_bytes(),
                    item,
                );
            }
        }
        Some(dir)
    }

    /// Totais do que já foi gerado.
    #[must_use]
    pub const fn totals(&self) -> LargeTotals {
        self.totals
    }
}
