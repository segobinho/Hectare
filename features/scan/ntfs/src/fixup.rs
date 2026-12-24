//! Marcas de fim de setor.
//!
//! Ao gravar um registro, o NTFS troca os dois últimos bytes de cada 512 por
//! um número que muda a cada gravação, e guarda os originais no cabeçalho. Se
//! um dos pedaços tiver outro número, a gravação parou no meio.

use crate::{NtfsError, bytes::u16_at};

#[cfg(test)]
mod tests;

/// Distância entre as marcas. Não depende do tamanho do setor.
const STRIDE: usize = 512;

/// Confere as marcas e devolve os bytes originais ao lugar.
///
/// Se falhar, o registro pode ter sido corrigido só em parte.
pub(crate) fn restore(record: &mut [u8]) -> Result<(), NtfsError> {
    let (blocks, rest) = record.as_chunks::<STRIDE>();
    let count = blocks.len();
    let list = usize::from(u16_at(record, 4).ok_or(NtfsError::Header)?);
    let len = usize::from(u16_at(record, 6).ok_or(NtfsError::Header)?);
    // A lista tem o número da gravação e um original por pedaço, e fica
    // inteira antes da primeira marca.
    if count == 0 || !rest.is_empty() || len != count + 1 || list + len * 2 > STRIDE - 2 {
        return Err(NtfsError::Header);
    }
    let mark = u16_at(record, list).ok_or(NtfsError::Header)?;
    for block in 1..=count {
        let original = u16_at(record, list + block * 2).ok_or(NtfsError::Header)?;
        let end = block * STRIDE - 2;
        let found = record
            .get_mut(end..end + 2)
            .filter(|found| **found == mark.to_le_bytes())
            .ok_or(NtfsError::TornRecord)?;
        found.copy_from_slice(&original.to_le_bytes());
    }
    Ok(())
}
