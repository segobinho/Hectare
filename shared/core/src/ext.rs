//! Extensões, cada uma guardada uma única vez.

use std::collections::HashMap;

#[cfg(test)]
mod tests;

/// Maior extensão reconhecida, em bytes. Acima disso, o texto depois do ponto
/// costuma ser parte do nome.
const MAX_LEN: usize = 16;

/// Extensão de um item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Extension<'a> {
    /// O nome não tem extensão.
    None,
    /// Há extensões demais, e esta não foi guardada.
    Other,
    /// Extensão sem o ponto, com as letras de A a Z em minúsculas.
    Known(&'a [u8]),
}

/// Número de uma extensão, igual em todos os itens da mesma árvore que a têm.
///
/// Serve para fazer uma conta por extensão, e não por arquivo. Veja
/// [`Tree::extensions`](crate::Tree::extensions).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ExtId(u16);

impl ExtId {
    /// Posição na lista de [`Tree::extensions`](crate::Tree::extensions).
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    pub(crate) const NONE: Self = Self(0);
    pub(crate) const OTHER: Self = Self(1);
    /// Posição da primeira extensão de verdade.
    const FIRST: usize = 2;
}

/// Texto curto o bastante para não precisar de alocação.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Text {
    bytes: [u8; MAX_LEN],
    len: u8,
}

impl Text {
    /// Extensão de `name`, já em minúsculas.
    fn from_name(name: &[u8]) -> Option<Self> {
        let dot = name.iter().rposition(|&byte| byte == b'.')?;
        let ext = &name[dot + 1..];
        // ".gitignore" é um nome inteiro, e não uma extensão.
        if dot == 0 || ext.is_empty() || ext.len() > MAX_LEN {
            return None;
        }
        let mut bytes = [0; MAX_LEN];
        bytes[..ext.len()].copy_from_slice(ext);
        bytes.make_ascii_lowercase();
        Some(Self {
            bytes,
            len: ext.len() as u8,
        })
    }

    fn as_bytes(&self) -> &[u8] {
        &self.bytes[..usize::from(self.len)]
    }
}

/// Extensões conhecidas pela árvore.
#[derive(Clone, Debug, Default)]
pub(crate) struct ExtTable {
    texts: Vec<Text>,
    ids: HashMap<Text, ExtId>,
}

impl ExtTable {
    /// Encontra ou guarda a extensão de um nome de arquivo.
    pub(crate) fn intern(&mut self, name: &[u8]) -> ExtId {
        let Some(text) = Text::from_name(name) else {
            return ExtId::NONE;
        };
        if let Some(&id) = self.ids.get(&text) {
            return id;
        }
        let Ok(position) = u16::try_from(self.texts.len() + ExtId::FIRST) else {
            return ExtId::OTHER;
        };
        let id = ExtId(position);
        self.texts.push(text);
        self.ids.insert(text, id);
        id
    }

    /// Todas as extensões, na ordem dos números.
    pub(crate) fn all(&self) -> impl Iterator<Item = Extension<'_>> {
        let known = self
            .texts
            .iter()
            .map(|text| Extension::Known(text.as_bytes()));
        [Extension::None, Extension::Other].into_iter().chain(known)
    }

    pub(crate) fn get(&self, id: ExtId) -> Extension<'_> {
        match id {
            ExtId::NONE => Extension::None,
            ExtId::OTHER => Extension::Other,
            ExtId(position) => {
                Extension::Known(self.texts[usize::from(position) - ExtId::FIRST].as_bytes())
            }
        }
    }

    /// Memória aproximada, porque o `HashMap` não informa a dele.
    pub(crate) fn memory(&self) -> usize {
        self.texts.capacity() * size_of::<Text>()
            + self.ids.capacity() * (size_of::<(Text, ExtId)>() + 1)
    }
}
