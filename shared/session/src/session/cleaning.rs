//! A lista de limpeza do que está aberto.

use super::{Content, Session};
use crate::CleanupList;
use gpui_kit::Context;
use hectare_core::ItemPath;

impl Session {
    /// O que a pessoa separou para apagar.
    #[must_use]
    pub const fn cleanup(&self) -> &CleanupList {
        &self.cleanup
    }

    /// Indica se dá para apagar a partir desta leitura. Uma leitura cancelada
    /// ou em andamento não mostra tudo que há em uma pasta, e em um disco que
    /// foi desconectado não há o que apagar.
    #[must_use]
    pub const fn can_clean(&self) -> bool {
        self.is_whole && !self.is_disconnected && matches!(self.content, Content::Ready(_))
    }

    /// Põe itens na lista de limpeza, já conferidos por quem conhece os lugares
    /// protegidos. Uma leitura salva não aceita nenhum.
    pub fn add_to_cleanup(
        &mut self,
        items: impl IntoIterator<Item = ItemPath>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.taken.is_some() {
            return;
        }
        for item in items {
            self.cleanup.add(item);
        }
        cx.notify();
    }

    /// Tira um item da lista de limpeza.
    pub fn remove_from_cleanup(&mut self, item: &ItemPath, cx: &mut Context<'_, Self>) {
        if self.cleanup.remove(item) {
            cx.notify();
        }
    }

    /// Marca ou desmarca um item da lista de limpeza.
    pub fn check_for_cleanup(
        &mut self,
        item: &ItemPath,
        checked: bool,
        cx: &mut Context<'_, Self>,
    ) {
        if self.cleanup.check(item, checked) {
            cx.notify();
        }
    }
}
