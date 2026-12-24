//! Atributos: tudo que um registro guarda sobre um arquivo.

use crate::bytes::{slice, u8_at, u16_at, u32_at, u64_at};

/// Fim da lista de atributos.
const END: u32 = u32::MAX;
/// O conteúdo pode ter buracos ou blocos compactados.
const COMPRESSED: u16 = 0x00FF;
const SPARSE: u16 = 0x8000;

/// Tipo de um atributo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Kind(pub u32);

impl Kind {
    /// Datas e atributos do arquivo.
    pub const STANDARD_INFORMATION: Self = Self(0x10);
    /// Lista dos registros de um arquivo que não cabe em um só.
    pub const ATTRIBUTE_LIST: Self = Self(0x20);
    /// Um nome e a pasta em que ele está.
    pub const FILE_NAME: Self = Self(0x30);
    /// Conteúdo. O principal não tem nome, e os fluxos extras têm.
    pub const DATA: Self = Self(0x80);
    /// Link, junção ou outro ponto de reanálise.
    pub const REPARSE_POINT: Self = Self(0xC0);
}

/// Um atributo de um registro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attribute<'a> {
    /// Tipo.
    pub kind: Kind,
    /// Nome em UTF-16. Vazio na maioria.
    pub name: &'a [u8],
    /// Onde o valor está.
    pub body: Body<'a>,
}

/// Lugar em que o valor de um atributo está.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body<'a> {
    /// No próprio registro.
    Resident(&'a [u8]),
    /// Em outra parte do disco.
    NonResident(Extent<'a>),
}

/// Parte de um valor que está fora do registro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extent<'a> {
    /// Posição desta parte no valor, em clusters.
    pub first_cluster: u64,
    /// Tamanho do valor inteiro. Só vem na primeira parte.
    pub size: Option<StreamSize>,
    /// Quantos bytes do valor já foram gravados. O que vem depois é lixo no
    /// disco. É zero nas continuações.
    pub initialized: u64,
    /// Lista de trechos, para [`runs`](crate::runs).
    pub runs: &'a [u8],
}

/// Tamanho de um conteúdo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StreamSize {
    /// Tamanho do conteúdo.
    pub logical: u64,
    /// Espaço ocupado no disco.
    pub disk: u64,
}

impl Body<'_> {
    /// Tamanho do valor inteiro. `None` se esta parte não for a primeira.
    #[must_use]
    pub fn size(&self) -> Option<StreamSize> {
        match self {
            // Dentro do registro, o Windows conta múltiplos de 8 bytes.
            Self::Resident(value) => Some(StreamSize {
                logical: value.len() as u64,
                disk: value.len().next_multiple_of(8) as u64,
            }),
            Self::NonResident(extent) => extent.size,
        }
    }
}

/// Separa o primeiro atributo do resto. O atributo é `None` no fim da lista, e
/// a resposta inteira é `None` se os dados não fizerem sentido.
pub(crate) fn split_first(bytes: &[u8]) -> Option<(Option<Attribute<'_>>, &[u8])> {
    let kind = u32_at(bytes, 0)?;
    if kind == END {
        return Some((None, &[]));
    }
    // Todo atributo tem pelo menos o cabeçalho, então a lista sempre avança.
    let len = usize::try_from(u32_at(bytes, 4)?).ok()?;
    let (bytes, rest) = bytes.split_at_checked(len)?;
    let name_len = usize::from(u8_at(bytes, 9)?) * 2;
    let name = match name_len {
        0 => &[],
        len => slice(bytes, u16_at(bytes, 10)?.into(), len)?,
    };
    let body = match u8_at(bytes, 8)? {
        0 => {
            let len = usize::try_from(u32_at(bytes, 16)?).ok()?;
            Body::Resident(slice(bytes, u16_at(bytes, 20)?.into(), len)?)
        }
        1 => Body::NonResident(extent(bytes)?),
        _ => return None,
    };
    let attribute = Attribute {
        kind: Kind(kind),
        name,
        body,
    };
    Some((Some(attribute), rest))
}

fn extent(bytes: &[u8]) -> Option<Extent<'_>> {
    let first_cluster = u64_at(bytes, 16)?;
    let runs = bytes.get(usize::from(u16_at(bytes, 32)?)..)?;
    let size = if first_cluster == 0 {
        // Com buracos ou compactação, o espaço de verdade fica em um campo
        // que os outros não têm.
        let flags = u16_at(bytes, 12)?;
        let disk = if flags & (COMPRESSED | SPARSE) == 0 {
            40
        } else {
            64
        };
        Some(StreamSize {
            logical: size_at(bytes, 48)?,
            disk: size_at(bytes, disk)?,
        })
    } else {
        None
    };
    let initialized = match size {
        Some(_) => size_at(bytes, 56)?,
        None => 0,
    };
    Some(Extent {
        first_cluster,
        size,
        initialized,
        runs,
    })
}

/// Os tamanhos têm sinal, mas nunca são negativos.
fn size_at(bytes: &[u8], at: usize) -> Option<u64> {
    u64_at(bytes, at).filter(|&size| i64::try_from(size).is_ok())
}
