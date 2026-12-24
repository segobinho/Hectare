//! Nomes em sequência, sem uma alocação por item.

use crate::TreeError;

#[cfg(test)]
mod tests;

/// Maior nome aceito, em bytes: o que cabe em três bytes de comprimento.
///
/// Um nome de arquivo tem até 765 bytes. A folga é para o caminho da raiz.
const MAX_NAME: usize = (1 << 21) - 1;

/// Todos os nomes em um vetor só, cada um com o comprimento na frente.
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
        let position = self.end()?;
        let mut length = name.len();
        while length >= 0x80 {
            self.bytes.push((length & 0x7F) as u8 | 0x80);
            length >>= 7;
        }
        self.bytes.push(length as u8);
        self.bytes.extend_from_slice(name);
        Ok(position)
    }

    /// Confere se os nomes de `other` cabem, sem passar de `limit` bytes.
    /// Devolve quanto somar às posições deles depois de [`Self::append`].
    pub(crate) fn offset_for(&self, other: &Self, limit: u32) -> Result<u32, TreeError> {
        let total = self.bytes.len() + other.bytes.len();
        if total > limit as usize {
            return Err(TreeError::TooManyNameBytes);
        }
        self.end()
    }

    /// Copia todos os nomes de `other` para o fim.
    pub(crate) fn append(&mut self, other: &Self) {
        self.bytes.extend_from_slice(&other.bytes);
    }

    /// Nome guardado em `position`, que precisa ter vindo desta coleção.
    pub(crate) fn get(&self, position: u32) -> &[u8] {
        let mut start = position as usize;
        let mut length = 0;
        let mut shift = 0;
        loop {
            let byte = self.bytes[start];
            start += 1;
            length |= usize::from(byte & 0x7F) << shift;
            if byte & 0x80 == 0 {
                return &self.bytes[start..start + length];
            }
            shift += 7;
        }
    }

    pub(crate) fn shrink(&mut self) {
        self.bytes.shrink_to_fit();
    }

    pub(crate) fn len(&self) -> usize {
        self.bytes.len()
    }

    pub(crate) fn memory(&self) -> usize {
        self.bytes.capacity()
    }

    fn end(&self) -> Result<u32, TreeError> {
        u32::try_from(self.bytes.len()).map_err(|_| TreeError::TooManyNameBytes)
    }
}
