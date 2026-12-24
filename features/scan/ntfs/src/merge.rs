//! Junta o que os registros de um arquivo dizem sobre ele.

use crate::{
    Attribute, Body, FileName, NtfsError, Record, StreamSize,
    attribute::Kind,
    bytes::{u32_at, u64_at},
};

#[cfg(test)]
mod tests;

/// Atributo das pastas, no formato do Windows.
const DIRECTORY: u32 = 0x10;
/// Ponto de reanálise dos arquivos compactados pelo Windows por fora do NTFS.
const WOF_TAG: u32 = 0x8000_0017;
/// Nome do fluxo em que esses arquivos ficam, em UTF-16.
const WOF_STREAM: &[u8] = b"W\0o\0f\0C\0o\0m\0p\0r\0e\0s\0s\0e\0d\0D\0a\0t\0a\0";

/// O que um arquivo ou uma pasta tem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileFacts {
    /// Tamanho do conteúdo.
    pub logical: u64,
    /// Espaço que o conteúdo ocupa no disco.
    pub disk: u64,
    /// Espaço dos fluxos extras, que o Windows não mostra na lista da pasta.
    pub extra_streams: u64,
    /// Data de modificação, em centenas de nanossegundos desde 1601.
    pub modified: i64,
    /// Atributos, com os mesmos números do Windows.
    pub attributes: u32,
    /// Tipo do ponto de reanálise, em links, junções e outros.
    pub reparse_tag: Option<u32>,
}

/// O que um ou mais registros de um arquivo dizem.
///
/// Os registros podem ser lidos em qualquer ordem e juntados com
/// [`Self::join`]. O resultado é o mesmo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FileParts {
    content: StreamSize,
    /// Fluxo que pode ser o conteúdo compactado pelo Windows.
    wof: Option<u64>,
    extra_streams: u64,
    modified: i64,
    attributes: u32,
    reparse_tag: Option<u32>,
}

impl FileParts {
    /// Lê o que um registro diz.
    ///
    /// # Errors
    ///
    /// Falha se algum atributo do registro for inválido.
    pub fn read(record: &Record<'_>) -> Result<Self, NtfsError> {
        let mut parts = Self::default();
        if record.is_dir() {
            parts.attributes = DIRECTORY;
        }
        for attribute in record.attributes() {
            let attribute = attribute?;
            let part = match attribute.kind {
                Kind::DATA => Some(Self::data(&attribute)),
                Kind::STANDARD_INFORMATION => Self::information(&attribute),
                Kind::REPARSE_POINT => Self::reparse_point(&attribute),
                Kind::FILE_NAME => Some(Self {
                    reparse_tag: FileName::parse(&attribute)?.reparse_tag,
                    ..Self::default()
                }),
                _ => continue,
            };
            parts.join(&part.ok_or(NtfsError::Attribute)?);
        }
        Ok(parts)
    }

    /// Acrescenta o que outro registro do mesmo arquivo diz.
    pub fn join(&mut self, other: &Self) {
        let add = |total: &mut u64, more| *total = total.saturating_add(more);
        add(&mut self.content.logical, other.content.logical);
        add(&mut self.content.disk, other.content.disk);
        add(&mut self.extra_streams, other.extra_streams);
        self.wof = self.wof.max(other.wof);
        self.modified = self.modified.max(other.modified);
        self.attributes |= other.attributes;
        self.reparse_tag = self.reparse_tag.max(other.reparse_tag);
    }

    /// O resultado, quando todos os registros já foram juntados.
    #[must_use]
    pub fn facts(&self) -> FileFacts {
        // Nos arquivos compactados pelo Windows, o conteúdo principal é um
        // buraco, e o espaço está em outro fluxo.
        let (disk, not_content) = match (self.reparse_tag, self.wof) {
            (Some(WOF_TAG), Some(wof)) => (self.content.disk.saturating_add(wof), 0),
            (_, wof) => (self.content.disk, wof.unwrap_or(0)),
        };
        FileFacts {
            logical: self.content.logical,
            disk,
            extra_streams: self.extra_streams.saturating_add(not_content),
            modified: self.modified,
            attributes: self.attributes,
            reparse_tag: self.reparse_tag,
        }
    }

    fn data(attribute: &Attribute<'_>) -> Self {
        let mut parts = Self::default();
        // As continuações não repetem o tamanho, então nada conta duas vezes.
        let size = attribute.body.size().unwrap_or_default();
        match attribute.name {
            [] => parts.content = size,
            WOF_STREAM => parts.wof = Some(size.disk),
            _ => parts.extra_streams = size.disk,
        }
        parts
    }

    fn information(attribute: &Attribute<'_>) -> Option<Self> {
        let Body::Resident(value) = attribute.body else {
            return None;
        };
        Some(Self {
            modified: u64_at(value, 8)?.cast_signed(),
            attributes: u32_at(value, 32)?,
            ..Self::default()
        })
    }

    fn reparse_point(attribute: &Attribute<'_>) -> Option<Self> {
        Some(Self {
            reparse_tag: match attribute.body {
                Body::Resident(value) => Some(u32_at(value, 0)?),
                // O valor está fora, mas o nome do arquivo repete o tipo.
                Body::NonResident(_) => None,
            },
            ..Self::default()
        })
    }
}
