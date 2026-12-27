//! Nomes em sequência, sem uma alocação por item.

use crate::TreeError;

#[cfg(test)]
mod tests;

/// Maior nome aceito, em bytes: o que cabe em três bytes de comprimento.
///
/// Um nome de arquivo tem até 765 bytes. A folga é para o caminho da raiz.
const MAX_NAME: usize = (1 << 21) - 1;

const SHIFT: u32 = 22;
/// Bytes em cada bloco de [`NamePages`].
const PAGE: usize = 1 << SHIFT;

// O maior nome cabe em um bloco, com os três bytes do comprimento.
const _: () = assert!(MAX_NAME + 3 <= PAGE);

/// Nomes de um lote em um vetor só, cada um com o comprimento na frente.
///
/// O comprimento usa 7 bits por byte, e o bit mais alto avisa que há mais.
/// Assim, nomes de até 127 bytes gastam um único byte a mais.
#[derive(Clone, Debug, Default)]
pub(crate) struct NameArena {
    bytes: Vec<u8>,
}

impl NameArena {
    /// Guarda um nome e devolve a posição dele.
    pub(crate) fn push(&mut self, name: &[u8]) -> Result<u32, TreeError> {
        if name.len() > MAX_NAME {
            return Err(TreeError::NameTooLong(name.len()));
        }
        let position = u32::try_from(self.bytes.len()).map_err(|_| TreeError::TooManyNameBytes)?;
        let mut length = name.len();
        while length >= 0x80 {
            self.bytes.push((length & 0x7F) as u8 | 0x80);
            length >>= 7;
        }
        self.bytes.push(length as u8);
        self.bytes.extend_from_slice(name);
        Ok(position)
    }

    pub(crate) const fn len(&self) -> usize {
        self.bytes.len()
    }
}

/// Todos os nomes da árvore, em blocos. Um nome nunca se divide entre dois.
#[derive(Clone, Debug, Default)]
pub(crate) struct NamePages {
    pages: Vec<Vec<u8>>,
}

impl NamePages {
    /// Confere se os nomes de `batch` cabem, sem passar de `limit`.
    pub(crate) fn check_room(&self, batch: &NameArena, limit: u32) -> Result<(), TreeError> {
        let (end, added) = (self.end(), batch.len());
        // O nome que não cabe no fim de um bloco vai para o seguinte. A sobra
        // é menor que o próprio nome, então todas somam menos que o lote.
        let waste = if end % PAGE + added > PAGE { added } else { 0 };
        if end + added + waste > limit as usize {
            return Err(TreeError::TooManyNameBytes);
        }
        Ok(())
    }

    /// Copia o nome que `batch` guarda em `position` e devolve a posição nova.
    /// Antes, [`Self::check_room`] precisa aceitar o lote.
    pub(crate) fn copy(&mut self, batch: &NameArena, position: u32) -> u32 {
        self.insert(entry_at(&batch.bytes, position as usize))
    }

    /// Copia um nome de outra coleção. Quem chama confere antes, com
    /// [`Self::fits`], se tudo cabe.
    pub(crate) fn copy_from(&mut self, other: &Self, position: u32) -> u32 {
        let page = &other.pages[(position >> SHIFT) as usize];
        self.insert(entry_at(page, position as usize % PAGE))
    }

    /// Indica se todas as posições cabem em 32 bits.
    pub(crate) fn fits(&self) -> bool {
        u32::try_from(self.end()).is_ok()
    }

    fn insert(&mut self, entry: &[u8]) -> u32 {
        let full = |page: &Vec<u8>| page.len() + entry.len() > PAGE;
        if self.pages.last().is_none_or(full) {
            let room = if self.pages.is_empty() { 0 } else { PAGE };
            self.pages.push(Vec::with_capacity(room));
        }
        let position = self.end() as u32;
        if let Some(page) = self.pages.last_mut() {
            page.extend_from_slice(entry);
        }
        position
    }

    /// Nome guardado em `position`, que precisa ter vindo desta coleção.
    pub(crate) fn get(&self, position: u32) -> &[u8] {
        let page = &self.pages[(position >> SHIFT) as usize];
        let entry = &page[position as usize % PAGE..];
        let (skip, length) = read_length(entry);
        &entry[skip..skip + length]
    }

    pub(crate) fn shrink(&mut self) {
        if let Some(last) = self.pages.last_mut() {
            last.shrink_to_fit();
        }
    }

    pub(crate) fn memory(&self) -> usize {
        self.pages.iter().map(Vec::capacity).sum()
    }

    /// Posição seguinte ao último nome.
    fn end(&self) -> usize {
        self.pages
            .last()
            .map_or(0, |last| (self.pages.len() - 1) * PAGE + last.len())
    }
}

/// Um nome com o comprimento na frente.
fn entry_at(bytes: &[u8], start: usize) -> &[u8] {
    let (skip, length) = read_length(&bytes[start..]);
    &bytes[start..start + skip + length]
}

/// Bytes gastos com o comprimento, e o comprimento.
fn read_length(entry: &[u8]) -> (usize, usize) {
    let (mut used, mut length) = (0, 0);
    loop {
        let byte = entry[used];
        length |= usize::from(byte & 0x7F) << (7 * used);
        used += 1;
        if byte & 0x80 == 0 {
            return (used, length);
        }
    }
}
