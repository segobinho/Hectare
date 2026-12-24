//! Registros da MFT.

use crate::{
    Attribute, FileName, NtfsError,
    attribute::{self, Kind},
    bytes::{u16_at, u32_at, u64_at},
    fixup,
};

#[cfg(test)]
mod tests;

/// Identificação de um arquivo no volume.
///
/// Tem o número do registro e quantas vezes ele já foi reaproveitado. Se o
/// segundo não combinar, o registro hoje é de outro arquivo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FileRef(u64);

impl FileRef {
    /// Interpreta os 8 bytes em que o NTFS guarda a identificação.
    #[must_use]
    pub const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }

    /// Número do registro, a posição dele na MFT.
    #[must_use]
    pub const fn index(self) -> u64 {
        self.0 & 0xFFFF_FFFF_FFFF
    }

    /// Quantas vezes o registro já foi reaproveitado.
    #[must_use]
    pub const fn sequence(self) -> u16 {
        (self.0 >> 48) as u16
    }
}

/// Um registro conferido.
#[derive(Clone, Copy, Debug)]
pub struct Record<'a> {
    /// Só a parte em uso.
    bytes: &'a [u8],
    attributes: usize,
    sequence: u16,
    flags: u16,
    base: u64,
}

impl<'a> Record<'a> {
    /// Confere um registro e corrige as marcas de setor no próprio bloco.
    ///
    /// Por causa da correção, o mesmo bloco não pode ser interpretado duas
    /// vezes.
    ///
    /// # Errors
    ///
    /// Falha se o registro não tiver a marca `FILE`, se a gravação tiver sido
    /// interrompida ou se o cabeçalho for inválido.
    pub fn parse(bytes: &'a mut [u8]) -> Result<Self, NtfsError> {
        if !bytes.starts_with(b"FILE") {
            return Err(NtfsError::Signature);
        }
        fixup::restore(bytes)?;
        Self::header(bytes).ok_or(NtfsError::Header)
    }

    fn header(bytes: &'a [u8]) -> Option<Self> {
        let used = u32_at(bytes, 24)?;
        Some(Self {
            bytes: bytes.get(..usize::try_from(used).ok()?)?,
            attributes: u16_at(bytes, 20)?.into(),
            sequence: u16_at(bytes, 16)?,
            flags: u16_at(bytes, 22)?,
            base: u64_at(bytes, 32)?,
        })
    }

    /// O registro está em uso. Se não estiver, o arquivo foi apagado.
    #[must_use]
    pub const fn in_use(&self) -> bool {
        self.flags & 1 != 0
    }

    /// O registro é de uma pasta.
    #[must_use]
    pub const fn is_dir(&self) -> bool {
        self.flags & 2 != 0
    }

    /// Quantas vezes o registro já foi reaproveitado.
    #[must_use]
    pub const fn sequence(&self) -> u16 {
        self.sequence
    }

    /// O registro principal do arquivo, se este for só uma continuação.
    #[must_use]
    pub const fn base(&self) -> Option<FileRef> {
        match self.base {
            0 => None,
            raw => Some(FileRef(raw)),
        }
    }

    /// Percorre os atributos. Termina depois do primeiro erro.
    pub fn attributes(&self) -> impl Iterator<Item = Result<Attribute<'a>, NtfsError>> + use<'a> {
        let mut rest = self.bytes.get(self.attributes..);
        let mut done = false;
        std::iter::from_fn(move || {
            if done {
                return None;
            }
            match rest.and_then(attribute::split_first) {
                Some((attribute, next)) => {
                    rest = Some(next);
                    done = attribute.is_none();
                    attribute.map(Ok)
                }
                None => {
                    done = true;
                    Some(Err(NtfsError::Attribute))
                }
            }
        })
    }

    /// Percorre os nomes guardados neste registro, sem os nomes curtos do DOS.
    ///
    /// Um arquivo pode ter vários nomes, em pastas diferentes. Quando são
    /// muitos, ficam em mais de um registro.
    pub fn names(&self) -> impl Iterator<Item = Result<FileName<'a>, NtfsError>> + use<'a> {
        self.attributes().filter_map(|attribute| match attribute {
            Ok(attribute) if attribute.kind == Kind::FILE_NAME => FileName::parse(&attribute)
                .map(|name| (!name.is_dos()).then_some(name))
                .transpose(),
            Ok(_) => None,
            Err(error) => Some(Err(error)),
        })
    }
}
