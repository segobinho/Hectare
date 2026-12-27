//! Endereço de um item, que continua valendo de uma leitura para outra.

use crate::{NodeId, Tree};
use std::{fmt, sync::Arc};

#[cfg(test)]
mod tests;

/// Nenhum sistema aceita este byte em um nome.
const SEPARATOR: u8 = 0;

/// Nomes da raiz até um item, sem o caminho da própria raiz.
///
/// Um [`NodeId`] só vale para uma árvore. Este endereço acha o mesmo item na
/// árvore seguinte. Copiar custa pouco, porque os nomes são compartilhados.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ItemPath(Arc<[u8]>);

impl ItemPath {
    /// O endereço da raiz.
    #[must_use]
    pub fn root() -> Self {
        Self(Arc::new([]))
    }

    /// Indica se é a raiz.
    #[must_use]
    pub fn is_root(&self) -> bool {
        self.0.is_empty()
    }

    /// Endereço de um item que está dentro deste.
    #[must_use]
    pub fn child(&self, name: &[u8]) -> Self {
        let mut path = Vec::with_capacity(self.0.len() + 1 + name.len());
        if !self.is_root() {
            path.extend_from_slice(&self.0);
            path.push(SEPARATOR);
        }
        path.extend_from_slice(name);
        Self(path.into())
    }

    /// Pasta que contém o item, ou `None` na raiz.
    #[must_use]
    pub fn parent(&self) -> Option<Self> {
        if self.is_root() {
            return None;
        }
        let end = self.0.iter().rposition(|&byte| byte == SEPARATOR);
        Some(Self(self.0[..end.unwrap_or(0)].into()))
    }

    /// Nome do item. É vazio na raiz.
    #[must_use]
    pub fn name(&self) -> &[u8] {
        let start = self.0.iter().rposition(|&byte| byte == SEPARATOR);
        &self.0[start.map_or(0, |start| start + 1)..]
    }

    /// Nomes em ordem, da raiz até o item. É vazio na raiz.
    pub fn names(&self) -> impl Iterator<Item = &[u8]> {
        self.0
            .split(|&byte| byte == SEPARATOR)
            .filter(|name| !name.is_empty())
    }

    /// Indica se o item é `folder` ou está dentro dela, em qualquer nível.
    #[must_use]
    pub fn is_within(&self, folder: &Self) -> bool {
        folder.is_root()
            || self
                .0
                .strip_prefix(&*folder.0)
                .is_some_and(|rest| rest.first().is_none_or(|&byte| byte == SEPARATOR))
    }
}

impl<'a> FromIterator<&'a [u8]> for ItemPath {
    /// Junta os nomes da raiz até o item.
    fn from_iter<T: IntoIterator<Item = &'a [u8]>>(names: T) -> Self {
        let names: Vec<_> = names.into_iter().collect();
        Self(names.join(&SEPARATOR).into())
    }
}

impl Default for ItemPath {
    fn default() -> Self {
        Self::root()
    }
}

impl fmt::Debug for ItemPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.names().map(String::from_utf8_lossy))
            .finish()
    }
}

impl Tree {
    /// Procura um item pelo endereço.
    ///
    /// Percorre o conteúdo de cada pasta do caminho, então não serve para uso
    /// a cada quadro da tela.
    #[must_use]
    pub fn find(&self, path: &ItemPath) -> Option<NodeId> {
        path.names().try_fold(NodeId::ROOT, |folder, name| {
            self.children(folder)
                .find(|entry| entry.name() == name)
                .map(|entry| entry.id())
        })
    }

    /// Endereço de um item. Devolve `None` se ele não existe.
    #[must_use]
    pub fn item_path(&self, id: NodeId) -> Option<ItemPath> {
        let mut entry = self.get(id)?;
        let mut names = Vec::new();
        while let Some(parent) = entry.parent() {
            names.push(entry.name());
            entry = self.get(parent)?;
        }
        Some(names.into_iter().rev().collect())
    }
}
