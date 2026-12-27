//! A limpeza vista pela janela: o que vai para a lista e a ida e volta da tela.

use super::{Main, Page};
use gpui_kit::{App, AppContext as _, Context, Window};
use hectare_core::ItemPath;
use hectare_ops_ui::Cleaner;

impl Main {
    pub(super) fn open_cleanup(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.is_place_page() {
            self.before_cleanup = self.page;
            self.cleaner.update(cx, Cleaner::open);
            self.show(Page::Cleanup, window, cx);
        }
    }

    /// Item selecionado na tela atual.
    pub(super) fn selected(&self, cx: &App) -> Option<ItemPath> {
        match self.page {
            Page::Explore => self.session.read(cx).selected().cloned(),
            Page::Analyze => self.analyzer.read(cx).selected(cx),
            // A comparação só mostra. Para apagar, a pessoa vai ao Explorar.
            Page::Home
            | Page::Issues
            | Page::Compare
            | Page::Cleanup
            | Page::Saved
            | Page::Settings => None,
        }
    }

    pub(super) fn toggle_cleanup(&self, item: Option<ItemPath>, cx: &mut Context<'_, Self>) {
        if let Some(item) = item {
            self.cleaner
                .update(cx, |cleaner, cx| cleaner.toggle(&item, cx));
        }
    }

    pub(super) fn reveal(&self, item: &ItemPath, cx: &App) {
        let Some(mut path) = self.session.read(cx).system_path(item) else {
            return;
        };
        // Em uma leitura salva, o item pode não existir mais. Um disco de rede
        // pode demorar para responder.
        let nearest = cx.background_spawn(async move {
            while !path.exists() && path.pop() {}
            path
        });
        cx.spawn(async move |cx| {
            let path = nearest.await;
            cx.update(|cx| cx.reveal_path(&path));
        })
        .detach();
    }
}
