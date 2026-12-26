//! Quanto cada tipo e cada idade ocupam.

use crate::{Cancel, parallel::walk};
use hectare_core::{Age, ByteSize, EntryKind, FileKind, Timestamp, Tree};

#[cfg(test)]
mod tests;

/// Parte dos arquivos.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Share {
    /// Quantos arquivos. Um arquivo com vários nomes conta uma vez por nome.
    pub files: u64,
    /// Quanto eles ocupam no disco.
    pub disk: ByteSize,
}

impl Share {
    fn add(&mut self, other: Self) {
        self.files += other.files;
        // A soma da árvore inteira já coube em 64 bits.
        self.disk = ByteSize::new(self.disk.bytes() + other.disk.bytes());
    }
}

/// Os arquivos da árvore, divididos de duas formas. Cada divisão soma todos.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    kinds: [Share; FileKind::ALL.len()],
    ages: [Share; Age::ALL.len()],
    /// Arquivos sem data, que não entram em nenhuma idade.
    pub undated: Share,
}

impl Summary {
    /// Arquivos de um tipo.
    #[must_use]
    pub const fn kind(&self, kind: FileKind) -> Share {
        self.kinds[kind as usize]
    }

    /// Arquivos de uma faixa de idade.
    #[must_use]
    pub const fn age(&self, age: Age) -> Share {
        self.ages[age as usize]
    }

    /// Todos os arquivos.
    #[must_use]
    pub fn total(&self) -> Share {
        let mut total = Share::default();
        self.kinds.iter().for_each(|&share| total.add(share));
        total
    }

    fn add(&mut self, other: &Self) {
        let (mine, others) = (&mut self.kinds, &other.kinds);
        mine.iter_mut().zip(others).for_each(|(a, &b)| a.add(b));
        let (mine, others) = (&mut self.ages, &other.ages);
        mine.iter_mut().zip(others).for_each(|(a, &b)| a.add(b));
        self.undated.add(other.undated);
    }
}

/// Soma os arquivos por tipo e por idade, contada a partir de `now`.
///
/// Devolve `None` se alguém cancelar.
#[must_use]
pub fn summarize(tree: &Tree, now: Timestamp, cancel: &Cancel) -> Option<Summary> {
    let kinds: Vec<_> = tree.extensions().map(FileKind::of_extension).collect();
    let parts = walk(tree, cancel, |summary: &mut Summary, part| {
        for entry in part.filter(|entry| entry.kind() == EntryKind::File) {
            let share = Share {
                files: 1,
                disk: entry.disk(),
            };
            let kind = kinds[entry.extension_id().index()];
            summary.kinds[kind as usize].add(share);
            match entry.modified() {
                Some(modified) => summary.ages[Age::at(now, modified) as usize].add(share),
                None => summary.undated.add(share),
            }
        }
    })?;
    let mut total = Summary::default();
    parts.iter().for_each(|part| total.add(part));
    Some(total)
}
