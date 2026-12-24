//! Interpreta a lista que o Windows devolve para uma pasta.
//!
//! O código é seguro e confere cada posição. Uma lista estragada vira um erro.

use hectare_core::Timestamp;
use std::{io, mem::offset_of};
use windows_sys::Win32::Storage::FileSystem::FILE_ID_EXTD_DIR_INFO as Raw;

#[cfg(test)]
mod tests;

/// Segundos entre 1601, onde o Windows começa a contar, e 1970.
const EPOCH: i64 = 11_644_473_600;
/// O Windows conta o tempo em centenas de nanossegundos.
const TICKS: i64 = 10_000_000;

/// Um item da lista.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Entry<'a> {
    pub(super) attributes: u32,
    pub(super) reparse_tag: u32,
    pub(super) id: u128,
    pub(super) allocated: u64,
    pub(super) logical: u64,
    pub(super) modified: Option<Timestamp>,
    /// Nome em UTF-16, como veio na lista.
    pub(super) name: &'a [u8],
}

impl Entry<'_> {
    /// As unidades de UTF-16 do nome.
    pub(super) fn name(&self) -> impl Iterator<Item = u16> {
        let units = self.name.as_chunks().0;
        units.iter().map(|&unit| u16::from_le_bytes(unit))
    }

    /// A própria pasta ou a de cima, que o Windows põe na lista.
    pub(super) fn is_dots(&self) -> bool {
        matches!(self.name, [b'.', 0] | [b'.', 0, b'.', 0])
    }
}

/// Percorre uma lista. Termina depois do primeiro erro.
pub(super) fn entries(list: &[u8]) -> impl Iterator<Item = io::Result<Entry<'_>>> {
    let mut rest = Some(list);
    std::iter::from_fn(move || {
        let list = rest.take()?;
        let Some((entry, next)) = first(list) else {
            let error = "o Windows devolveu uma lista inválida";
            return Some(Err(io::Error::new(io::ErrorKind::InvalidData, error)));
        };
        rest = next;
        Some(Ok(entry))
    })
}

/// O primeiro item da lista e o que vem depois dele. `None` se os dados não
/// fizerem sentido.
fn first(list: &[u8]) -> Option<(Entry<'_>, Option<&[u8]>)> {
    let name = offset_of!(Raw, FileName);
    let name_len = u32_at(list, offset_of!(Raw, FileNameLength))? as usize;
    let time = i64::from_le_bytes(bytes_at(list, offset_of!(Raw, LastWriteTime))?);
    let entry = Entry {
        attributes: u32_at(list, offset_of!(Raw, FileAttributes))?,
        reparse_tag: u32_at(list, offset_of!(Raw, ReparsePointTag))?,
        id: u128::from_le_bytes(bytes_at(list, offset_of!(Raw, FileId))?),
        allocated: size_at(list, offset_of!(Raw, AllocationSize))?,
        logical: size_at(list, offset_of!(Raw, EndOfFile))?,
        modified: Timestamp::from_unix(time.div_euclid(TICKS) - EPOCH),
        name: list.get(name..name.checked_add(name_len)?)?,
    };
    if entry.name.is_empty() || !name_len.is_multiple_of(2) {
        return None;
    }
    let next = match u32_at(list, offset_of!(Raw, NextEntryOffset))? as usize {
        0 => None,
        // Avança sempre, então uma lista estragada não prende a varredura.
        offset if offset >= name + name_len => Some(list.get(offset..)?),
        _ => return None,
    };
    Some((entry, next))
}

fn bytes_at<const N: usize>(list: &[u8], offset: usize) -> Option<[u8; N]> {
    list.get(offset..)?.first_chunk().copied()
}

fn u32_at(list: &[u8], offset: usize) -> Option<u32> {
    bytes_at(list, offset).map(u32::from_le_bytes)
}

/// Os tamanhos vêm com sinal, mas nunca são negativos.
fn size_at(list: &[u8], offset: usize) -> Option<u64> {
    i64::from_le_bytes(bytes_at(list, offset)?).try_into().ok()
}
