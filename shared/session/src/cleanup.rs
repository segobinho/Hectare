//! Lista do que a pessoa separou para apagar. Aqui nada é apagado.

use gpui_kit::{Action, actions};
use hectare_core::ItemPath;
use std::{collections::BTreeMap, ops::Bound};

#[cfg(test)]
mod tests;

actions!(
    cleanup,
    [
        /// Põe o item selecionado na lista de limpeza, ou o tira dela.
        ToggleSelected,
        /// Abre a lista de limpeza.
        OpenCleanup,
    ]
);

/// Pedido para pôr itens na lista de limpeza. Quem atende é a janela, porque a
/// proteção é de outra fatia.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = cleanup, no_json)]
pub struct AddToCleanup(pub Vec<ItemPath>);

/// Pedido para pôr um item na lista de limpeza ou, se já estiver nela, tirar.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = cleanup, no_json)]
pub struct ToggleCleanup(pub ItemPath);

/// Pedido para mostrar um item no programa de arquivos do sistema.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = cleanup, no_json)]
pub struct RevealItem(pub ItemPath);

/// Situação de um item em relação à lista de limpeza.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listed {
    /// Não está na lista.
    No,
    /// Está na lista.
    Yes,
    /// Está dentro de uma pasta da lista, e vai com ela.
    Inside,
}

/// Itens separados para apagar. Nenhum fica dentro de outro.
///
/// Em ordem de endereço, o que está dentro de uma pasta vem logo depois dela.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CleanupList {
    /// O valor diz se o item está marcado.
    items: BTreeMap<ItemPath, bool>,
}

impl CleanupList {
    /// Quantos itens há, marcados ou não.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Indica se não há nada.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Os itens, e se cada um está marcado.
    pub fn iter(&self) -> impl Iterator<Item = (&ItemPath, bool)> {
        self.items.iter().map(|(item, &checked)| (item, checked))
    }

    /// Indica se um item da lista está marcado.
    #[must_use]
    pub fn is_checked(&self, item: &ItemPath) -> bool {
        self.items.get(item).copied().unwrap_or(false)
    }

    /// Diz se um item está na lista.
    #[must_use]
    pub fn status(&self, item: &ItemPath) -> Listed {
        if self.items.contains_key(item) {
            return Listed::Yes;
        }
        let mut above = std::iter::successors(item.parent(), ItemPath::parent);
        if above.any(|folder| self.items.contains_key(&folder)) {
            Listed::Inside
        } else {
            Listed::No
        }
    }

    /// Põe um item, já marcado. Os que estão dentro dele saem da lista, porque
    /// vão junto.
    pub(crate) fn add(&mut self, item: ItemPath) {
        if self.status(&item) == Listed::Inside {
            return;
        }
        self.remove(&item);
        self.items.insert(item, true);
    }

    /// Tira um item e os que estão dentro dele. Devolve se algo mudou.
    pub(crate) fn remove(&mut self, item: &ItemPath) -> bool {
        let before = self.items.len();
        self.items.remove(item);
        let after = (Bound::Excluded(item), Bound::Unbounded);
        let inside = self.items.range::<ItemPath, _>(after);
        let inside = inside.take_while(|(other, _)| other.is_within(item));
        let inside: Vec<_> = inside.map(|(other, _)| other.clone()).collect();
        for other in inside {
            self.items.remove(&other);
        }
        before != self.items.len()
    }

    /// Marca ou desmarca. Devolve se algo mudou.
    pub(crate) fn check(&mut self, item: &ItemPath, checked: bool) -> bool {
        let Some(current) = self.items.get_mut(item) else {
            return false;
        };
        std::mem::replace(current, checked) != checked
    }

    pub(crate) fn retain(&mut self, mut keep: impl FnMut(&ItemPath) -> bool) {
        self.items.retain(|item, _| keep(item));
    }

    pub(crate) fn clear(&mut self) {
        self.items.clear();
    }
}
