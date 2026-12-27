//! Tela dos maiores arquivos.

use crate::{
    list::{FileList, Layout, OpenFile},
    work::Work,
};
use gpui_kit::{
    App, AppContext as _, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    ParentElement as _, Render, Styled as _, Subscription, Window, assets::IconName, div,
};
use hectare_analyze::{Found, largest};
use hectare_core::{ByteSize, ItemPath, Tree};
use hectare_design::{
    ActiveDesign as _,
    components::{empty_state, footer, footer_text},
};
use hectare_session::Session;
use rust_i18n::t;
use std::sync::Arc;

/// Quantos arquivos a lista tem.
const LIMIT: usize = 1_000;

/// Os maiores, sem importar a pasta.
pub(crate) struct LargestPage {
    session: Entity<Session>,
    tree: Option<Arc<Tree>>,
    /// Quantos foram achados e quanto somam.
    found: Option<(usize, ByteSize)>,
    working: Option<Work>,
    list: Entity<FileList>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<OpenFile> for LargestPage {}

impl LargestPage {
    pub(crate) fn new(
        session: Entity<Session>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let list = cx.new(|cx| FileList::new(session.clone(), Layout::Ranking, window, cx));
        let subscriptions = [
            cx.subscribe(&list, |_, _, event: &OpenFile, cx| cx.emit(event.clone())),
            // O rodapé mostra o arquivo selecionado.
            cx.observe(&list, |_, _, cx| cx.notify()),
        ];
        Self {
            session,
            tree: None,
            found: None,
            working: None,
            list,
            _subscriptions: subscriptions,
        }
    }

    /// Calcula de novo se `tree` for nova.
    pub(crate) fn refresh(&mut self, tree: Arc<Tree>, cx: &mut Context<'_, Self>) {
        let is_same = |old: &Arc<Tree>| Arc::ptr_eq(old, &tree);
        if self.tree.as_ref().is_some_and(is_same) {
            return;
        }
        self.tree = Some(tree.clone());
        let work = move |cancel: &_| largest(&tree, LIMIT, cancel);
        self.working = Some(Work::start(work, Self::show, cx));
    }

    /// Solta a árvore e a lista.
    pub(crate) fn clear(&mut self, cx: &mut Context<'_, Self>) {
        if self.tree.take().is_some() {
            self.working = None;
            self.found = None;
            self.list
                .update(cx, |list, cx| list.show(None, Arc::default(), cx));
        }
    }

    /// Solta uma árvore que já foi trocada por outra. A seleção fica.
    pub(crate) fn release(&mut self, current: &Arc<Tree>, cx: &mut Context<'_, Self>) {
        if self
            .tree
            .take_if(|old| !Arc::ptr_eq(old, current))
            .is_some()
        {
            self.working = None;
            self.list.update(cx, FileList::release);
        }
    }

    fn show(&mut self, found: Found, cx: &mut Context<'_, Self>) {
        self.working = None;
        self.found = Some((found.hits.len(), found.total));
        if let Some(tree) = self.tree.clone() {
            self.list
                .update(cx, |list, cx| list.update(tree, found.hits.into(), cx));
        }
        cx.notify();
    }

    /// Arquivo selecionado na lista.
    pub(crate) fn selected(&self, cx: &App) -> Option<ItemPath> {
        self.list.read(cx).selected(cx)
    }

    /// O arquivo selecionado ou, sem seleção, quanto a lista soma.
    pub(crate) fn footer(&self, cx: &App) -> Div {
        if let Some(file) = self.list.read(cx).selected(cx) {
            let name = String::from_utf8_lossy(file.name()).into_owned();
            let path = self.session.read(cx).full_path(&file).unwrap_or_default();
            return footer(cx).child(footer_text(Some(name.into()), path, cx));
        }
        let (Some((count, size)), Some(tree)) = (self.found, &self.tree) else {
            return footer(cx);
        };
        let language = cx.design().look.language;
        let title = match count {
            1 => t!("footer.largest.one"),
            _ => t!("footer.largest.many", count = language.count(count as u64)),
        };
        let detail = t!(
            "footer.total",
            size = language.size(size),
            total = language.size(tree.root().disk())
        );
        footer(cx).child(footer_text(Some(title.into()), detail, cx))
    }
}

impl Focusable for LargestPage {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.list.focus_handle(cx)
    }
}

impl Render for LargestPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        if matches!(self.found, Some((0, _))) {
            let (title, detail) = (t!("empty.title"), t!("empty.detail"));
            return empty_state(IconName::FolderOpen, title, detail, cx);
        }
        div().size_full().child(self.list.clone())
    }
}
