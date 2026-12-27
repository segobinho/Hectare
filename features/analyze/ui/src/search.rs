//! Tela de busca.

use crate::{
    actions::{ClearName, GoToResults, SEARCH},
    export::writer,
    filters::{Condition, filters},
    list::{FileList, Layout, OpenFile},
    work::Work,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _, Subscription,
    Window,
    assets::IconName,
    component::{
        Disableable as _,
        button::Button,
        h_flex,
        input::{Input, InputEvent, InputState},
        v_flex,
    },
    div,
    prelude::FluentBuilder as _,
};
use hectare_analyze::{Filter, Hit, search};
use hectare_core::{ByteSize, ItemPath, Timestamp, Tree};
use hectare_design::{
    ActiveDesign as _, Design, Part, Space, TextSize,
    components::{button, empty_state, footer, footer_text},
};
use hectare_exporter::Exporter;
use hectare_session::{AddToCleanup, Session};
use rust_i18n::t;
use std::{path::PathBuf, sync::Arc};

/// Quantos resultados vão de uma vez para a lista de limpeza. Uma lista maior
/// ninguém confere.
const MOST_TO_CLEAN: usize = 10_000;

/// Resultado em tela, com a árvore a que ele pertence.
pub(crate) struct Results {
    pub(crate) tree: Arc<Tree>,
    pub(crate) hits: Arc<[Hit]>,
    total: ByteSize,
}

/// A busca. Cada mudança no nome ou nos filtros procura de novo.
pub(crate) struct SearchPage {
    session: Entity<Session>,
    name: Entity<InputState>,
    filter: Filter,
    /// Lugar a que a pasta do filtro pertence.
    place: Option<PathBuf>,
    tree: Option<Arc<Tree>>,
    /// O filtro mudou, e os próximos resultados começam do alto.
    is_new: bool,
    /// Os últimos resultados ficam até os novos chegarem.
    results: Option<Results>,
    searching: Option<Work>,
    list: Entity<FileList>,
    exporter: Entity<Exporter>,
    _subscriptions: [Subscription; 4],
}

impl EventEmitter<OpenFile> for SearchPage {}

impl SearchPage {
    pub(crate) fn new(
        session: Entity<Session>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder(t!("search.name")));
        let list = cx.new(|cx| FileList::new(session.clone(), Layout::Results, window, cx));
        let exporter = cx.new(|_| Exporter::default());
        let subscriptions = [
            cx.subscribe(&name, |this, name, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let name = name.read(cx).value().to_string();
                    this.change(|filter| filter.name = name, cx);
                }
            }),
            cx.subscribe(&list, |_, _, event: &OpenFile, cx| cx.emit(event.clone())),
            cx.observe(&exporter, |_, _, cx| cx.notify()),
            // O texto do campo vazio acompanha o idioma.
            cx.observe_global_in::<Design>(window, |this, window, cx| {
                this.name.update(cx, |name, cx| {
                    name.set_placeholder(t!("search.name"), window, cx);
                });
            }),
        ];
        Self {
            session,
            name,
            filter: Filter::default(),
            place: None,
            tree: None,
            is_new: false,
            results: None,
            searching: None,
            list,
            exporter,
            _subscriptions: subscriptions,
        }
    }

    /// Procura em `tree`, se ela for nova.
    pub(crate) fn refresh(&mut self, tree: Arc<Tree>, cx: &mut Context<'_, Self>) {
        self.leave_old_place(cx);
        let is_same = |old: &Arc<Tree>| Arc::ptr_eq(old, &tree);
        if !self.tree.as_ref().is_some_and(is_same) {
            self.tree = Some(tree);
            self.search(cx);
        }
    }

    /// Solta a árvore e os resultados. O filtro continua.
    pub(crate) fn clear(&mut self, cx: &mut Context<'_, Self>) {
        self.leave_old_place(cx);
        if self.tree.take().is_some() {
            self.searching = None;
            self.results = None;
            self.list
                .update(cx, |list, cx| list.show(None, Arc::default(), cx));
            cx.notify();
        }
    }

    /// Uma pasta de um lugar não vale em outro.
    fn leave_old_place(&mut self, cx: &App) {
        let place = self.session.read(cx).place().map(|place| &place.path);
        if self.place.as_ref() != place {
            self.place = place.cloned();
            self.filter.folder = ItemPath::root();
        }
    }

    /// Solta uma árvore que já foi trocada por outra. O filtro e a seleção ficam.
    pub(crate) fn release(&mut self, current: &Arc<Tree>, cx: &mut Context<'_, Self>) {
        if self
            .tree
            .take_if(|old| !Arc::ptr_eq(old, current))
            .is_some()
        {
            self.searching = None;
            self.results = None;
            self.list.update(cx, FileList::release);
        }
    }

    /// Muda o filtro e procura de novo.
    pub(crate) fn change(&mut self, change: impl FnOnce(&mut Filter), cx: &mut Context<'_, Self>) {
        let before = self.filter.clone();
        change(&mut self.filter);
        if self.filter != before {
            self.is_new = true;
            self.search(cx);
            cx.notify();
        }
    }

    /// Limita a busca a uma pasta do lugar aberto.
    pub(crate) fn set_folder(&mut self, folder: ItemPath, cx: &mut Context<'_, Self>) {
        self.leave_old_place(cx);
        self.change(|filter| filter.folder = folder, cx);
    }

    /// Troca tudo por uma condição só.
    pub(crate) fn only(
        &mut self,
        condition: Condition,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.reset_name(window, cx);
        self.change(
            |filter| {
                *filter = Filter::default();
                condition.apply(filter);
            },
            cx,
        );
    }

    fn clear_filters(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.reset_name(window, cx);
        self.change(|filter| *filter = Filter::default(), cx);
        window.focus(&self.focus_handle(cx), cx);
    }

    fn clear_name(&mut self, _: &ClearName, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.reset_name(window, cx);
        self.change(|filter| filter.name.clear(), cx);
        window.focus(&self.focus_handle(cx), cx);
    }

    fn reset_name(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.name
            .update(cx, |name, cx| name.set_value("", window, cx));
    }

    /// Uma busca nova cancela a anterior.
    fn search(&mut self, cx: &mut Context<'_, Self>) {
        let Some(tree) = self.tree.clone() else {
            return;
        };
        let (filter, now) = (self.filter.clone(), Timestamp::now());
        let work = move |cancel: &_| {
            let found = search(&tree, &filter, now, cancel)?;
            Some(Results {
                tree,
                hits: found.hits.into(),
                total: found.total,
            })
        };
        self.searching = Some(Work::start(work, Self::show, cx));
    }

    fn show(&mut self, results: Results, cx: &mut Context<'_, Self>) {
        self.searching = None;
        let (tree, hits) = (results.tree.clone(), results.hits.clone());
        let is_new = std::mem::take(&mut self.is_new);
        self.list.update(cx, |list, cx| {
            if is_new {
                list.show(Some(tree), hits, cx);
            } else {
                list.update(tree, hits, cx);
            }
        });
        self.results = Some(results);
        cx.notify();
    }

    /// Quantos resultados há e quanto eles somam.
    pub(crate) fn footer(&self, cx: &App) -> Div {
        let Some(results) = &self.results else {
            return footer(cx);
        };
        let language = cx.design().look.language;
        let title = match results.hits.len() {
            1 => t!("footer.results.one"),
            count => t!("footer.results.many", count = language.count(count as u64)),
        };
        let detail = t!(
            "footer.total",
            size = language.size(results.total),
            total = language.size(results.tree.root().disk())
        );
        footer(cx)
            .child(footer_text(Some(title.into()), detail, cx))
            .children(self.add_all(results, cx))
    }

    /// Arquivo selecionado na lista.
    pub(crate) fn selected(&self, cx: &App) -> Option<ItemPath> {
        self.list.read(cx).selected(cx)
    }

    /// Botão que leva todos os resultados para a lista de limpeza.
    fn add_all(&self, results: &Results, cx: &App) -> Option<Button> {
        // Sem filtro, seriam todos os arquivos do lugar.
        if results.hits.is_empty() || self.filter.is_empty() || !self.session.read(cx).can_clean() {
            return None;
        }
        let is_too_many = results.hits.len() > MOST_TO_CLEAN;
        let (tree, hits) = (results.tree.clone(), results.hits.clone());
        let add = button("add-all", t!("footer.add_all"), cx)
            .flex_shrink_0()
            .disabled(is_too_many)
            .when(is_too_many, |button| {
                let most = cx.design().look.language.count(MOST_TO_CLEAN as u64);
                button.tooltip(t!("footer.too_many", count = most))
            })
            .on_click(move |_, window, cx| {
                let files = hits.iter().filter_map(|hit| tree.item_path(hit.id));
                window.dispatch_action(Box::new(AddToCleanup(files.collect())), cx);
            });
        Some(add)
    }

    fn bar(&self, cx: &mut Context<'_, Self>) -> Div {
        let design = cx.design();
        let space = design.space(Space::Small);
        h_flex()
            .w_full()
            .flex_shrink_0()
            .items_start()
            .gap(space)
            .px(design.space(Space::Medium))
            .py(space)
            .border_b_1()
            .border_color(design.colors.divider)
            .text_size(design.text(TextSize::Body))
            .child(
                // Os filtros que não cabem descem para outra linha.
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .flex_wrap()
                    .gap(space)
                    .child(
                        div()
                            .w(design.part(Part::Field))
                            .h(design.part(Part::Control))
                            .child(
                                Input::new(&self.name)
                                    .id("search-name")
                                    .size_full()
                                    .text_size(design.text(TextSize::Body)),
                            ),
                    )
                    .children(filters(&cx.entity(), &self.filter, cx)),
            )
            .child({
                let write = writer(self.results.as_ref(), design.look.language);
                Exporter::button(&self.exporter, t!("export.file").into(), write, cx)
            })
    }

    /// O que aparece no lugar da lista quando nada foi encontrado.
    fn nothing(&self, cx: &mut Context<'_, Self>) -> Div {
        if self.filter.is_empty() {
            let (title, detail) = (t!("empty.title"), t!("empty.detail"));
            return empty_state(IconName::FolderOpen, title, detail, cx);
        }
        let clear = button("clear-filters", t!("search.none.clear"), cx)
            .on_click(cx.listener(|this, _, window, cx| this.clear_filters(window, cx)));
        let (title, detail) = (t!("search.none.title"), t!("search.none.detail"));
        empty_state(IconName::SearchX, title, detail, cx).child(clear)
    }

    fn content(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        match &self.results {
            Some(results) if results.hits.is_empty() => self.nothing(cx).into_any_element(),
            _ => self.list.clone().into_any_element(),
        }
    }
}

impl Focusable for SearchPage {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.name.focus_handle(cx)
    }
}

impl Render for SearchPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let bar = self.bar(cx);
        let notice = self.exporter.update(cx, |exporter, cx| exporter.notice(cx));
        let content = self.content(cx);
        v_flex()
            .size_full()
            .key_context(SEARCH)
            .on_action(cx.listener(Self::clear_name))
            .on_action(cx.listener(|this, _: &GoToResults, window, cx| {
                this.list
                    .update(cx, |list, cx| list.focus_first(window, cx));
            }))
            .child(bar)
            .children(notice)
            .child(div().flex_1().min_h_0().w_full().child(content))
    }
}
