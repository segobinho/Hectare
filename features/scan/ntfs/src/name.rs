//! Nomes de arquivos.

use crate::{
    Attribute, Body, FileRef, NtfsError,
    bytes::{slice, u8_at, u32_at, u64_at},
};

#[cfg(test)]
mod tests;

/// Nome curto, no formato 8.3, que repete um nome longo.
const DOS: u8 = 2;
/// Atributo dos pontos de reanálise.
const REPARSE_POINT: u32 = 0x400;

/// Um nome de um arquivo, em uma pasta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileName<'a> {
    /// Pasta em que o nome está.
    pub parent: FileRef,
    units: &'a [u8],
    space: u8,
    pub(crate) reparse_tag: Option<u32>,
}

impl<'a> FileName<'a> {
    /// Interpreta o valor de um atributo de nome.
    pub(crate) fn parse(attribute: &Attribute<'a>) -> Result<Self, NtfsError> {
        // O NTFS sempre guarda os nomes dentro do registro.
        let Body::Resident(value) = attribute.body else {
            return Err(NtfsError::Attribute);
        };
        Self::from_value(value).ok_or(NtfsError::Attribute)
    }

    fn from_value(value: &'a [u8]) -> Option<Self> {
        let len = usize::from(u8_at(value, 64)?) * 2;
        let flags = u32_at(value, 56)?;
        let tag = u32_at(value, 60)?;
        Some(Self {
            parent: FileRef::from_raw(u64_at(value, 0)?),
            units: slice(value, 66, len).filter(|units| !units.is_empty())?,
            space: u8_at(value, 65)?,
            reparse_tag: (flags & REPARSE_POINT != 0).then_some(tag),
        })
    }

    pub(crate) const fn is_dos(&self) -> bool {
        self.space == DOS
    }

    /// As unidades de UTF-16 do nome. Pode haver metades soltas de pares.
    pub fn units(&self) -> impl Iterator<Item = u16> + use<'a> {
        let units = self.units.as_chunks().0;
        units.iter().map(|&unit| u16::from_le_bytes(unit))
    }
}
