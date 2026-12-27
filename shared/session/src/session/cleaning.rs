//! A lista de limpeza do que está aberto.

use super::{Content, Session};
use crate::CleanupList;
use gpui_kit::Context;
use hectare_core::{ItemPath, Tree};
use std::sync::Arc;

impl Session {
    /// O que a pessoa separou para apagar.
    #[must_use]
    pub const fn cleanup(&self) -> &CleanupList {
        &self.cleanup
    }

    /// Indica se dá para apagar a partir desta leitura. Uma leitura cancelada
    /// ou em andamento não mostra tudo que há em uma pasta.
    #[must_use]
    pub const fn can_clean(&self) -> bool {
        self.is_whole && matches!(self.content, Content::Ready(_))
    }

    /// Põe itens na lista de limpeza, já conferidos por quem conhece os lugares
    /// protegidos.
    pub fn add_to_cleanup(
        &mut self,
        items: impl IntoIterator<Item = ItemPath>,
        cx: &mut Context<'_, Self>,
    ) {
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

    /// Troca a árvore `old` por `new`, sem os itens que foram apagados do disco.
    /// Se `old` já não está na tela, `new` é descartada.
    pub fn show_cleaned(&mut self, old: &Arc<Tree>, new: Arc<Tree>, cx: &mut Context<'_, Self>) {
        if matches!(&self.content, Content::Ready(tree) if Arc::ptr_eq(tree, old)) {
            if self
                .selected
                .as_ref()
                .is_some_and(|item| new.find(item).is_none())
            {
                self.selected = None;
            }
            self.put(new, cx);
        }
    }
}
