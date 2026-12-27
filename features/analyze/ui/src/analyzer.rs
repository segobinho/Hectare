//! As quatro telas, e o que acontece entre elas.

use crate::{
    largest::LargestPage,
    list::OpenFile,
    search::SearchPage,
    summary::{SeeFiles, SummaryPage, View},
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, Render, Subscription, Window,
};
use hectare_core::ItemPath;
use hectare_design::components::footer;
use hectare_session::{Content, Session};

/// Uma das telas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnalyzeTab {
    /// Busca com filtros.
    Search,
    /// Maiores arquivos.
    Largest,
    /// Quanto cada tipo ocupa.
    Kinds,
    /// Quanto não muda há tempo.
    Ages,
}

/// Um arquivo foi escolhido, e a sessão já está na pasta dele. Falta a janela
/// mudar para a tela Explorar.
#[derive(Clone, Copy, Debug)]
pub struct ShowInExplorer;

/// As telas de análise do que está aberto.
pub struct Analyzer {
    session: Entity<Session>,
    tab: AnalyzeTab,
    /// Fora da vista, nada é calculado.
    is_shown: bool,
    search: Entity<SearchPage>,
    largest: Entity<LargestPage>,
    summary: Entity<SummaryPage>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ShowInExplorer> for Analyzer {}

impl Analyzer {
    /// Cria as telas, ainda fora da vista.
    pub fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let search = cx.new(|cx| SearchPage::new(session.clone(), window, cx));
        let largest = cx.new(|cx| LargestPage::new(session.clone(), window, cx));
        let summary = cx.new(SummaryPage::new);
        let subscriptions = vec![
            cx.observe(&session, |this, _, cx| this.refresh(cx)),
            // O rodapé é desenhado pela janela, com o que está nestas telas.
            cx.observe(&search, |_, _, cx| cx.notify()),
            cx.observe(&largest, |_, _, cx| cx.notify()),
            cx.subscribe(&search, |this, _, event, cx| this.open(event, cx)),
            cx.subscribe(&largest, |this, _, event, cx| this.open(event, cx)),
            cx.subscribe_in(
                &summary,
                window,
                |this, _, SeeFiles(condition), window, cx| {
                    this.search
                        .update(cx, |search, cx| search.only(condition.clone(), window, cx));
                    this.show(AnalyzeTab::Search, window, cx);
                },
            ),
        ];
        Self {
            session,
            tab: AnalyzeTab::Search,
            is_shown: false,
            search,
            largest,
            summary,
            _subscriptions: subscriptions,
        }
    }

    /// A tela atual, ou `None` se outra parte da janela está à vista.
    #[must_use]
    pub fn tab(&self) -> Option<AnalyzeTab> {
        self.is_shown.then_some(self.tab)
    }

    /// Mostra uma das telas e leva o teclado para ela.
    pub fn show(&mut self, tab: AnalyzeTab, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.tab = tab;
        self.set_shown(true, cx);
        window.focus(&self.focus_handle(cx), cx);
        cx.notify();
    }

    /// Diz se estas telas estão à vista. Fora dela, nada é calculado.
    pub fn set_shown(&mut self, is_shown: bool, cx: &mut Context<'_, Self>) {
        self.is_shown = is_shown;
        self.refresh(cx);
    }

    /// Mostra a busca limitada a uma pasta. A raiz é o lugar inteiro.
    pub fn search_in(&mut self, folder: ItemPath, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.search
            .update(cx, |search, cx| search.set_folder(folder, cx));
        self.show(AnalyzeTab::Search, window, cx);
    }

    /// Arquivo selecionado na tela atual.
    #[must_use]
    pub fn selected(&self, cx: &App) -> Option<ItemPath> {
        match self.tab {
            AnalyzeTab::Search => self.search.read(cx).selected(cx),
            AnalyzeTab::Largest => self.largest.read(cx).selected(cx),
            AnalyzeTab::Kinds | AnalyzeTab::Ages => None,
        }
    }

    /// Rodapé da tela atual.
    pub fn footer(&self, cx: &App) -> Div {
        match self.tab {
            AnalyzeTab::Search => self.search.read(cx).footer(cx),
            AnalyzeTab::Largest => self.largest.read(cx).footer(cx),
            AnalyzeTab::Kinds | AnalyzeTab::Ages => footer(cx),
        }
    }

    /// Calcula a tela atual, se o que está aberto mudou.
    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        let session = self.session.read(cx);
        let Content::Ready(tree) = session.content() else {
            // Durante a leitura, a árvore antiga não pode ficar presa aqui: seriam
            // duas na memória.
            self.search.update(cx, SearchPage::clear);
            self.largest.update(cx, LargestPage::clear);
            self.summary.update(cx, SummaryPage::clear);
            return;
        };
        let tree = tree.clone();
        // Enquanto o disco é acompanhado, a árvore é trocada muitas vezes. Quem
        // não está à vista não pode segurar as antigas.
        let is_shown = |tabs: &[AnalyzeTab]| self.is_shown && tabs.contains(&self.tab);
        if !is_shown(&[AnalyzeTab::Search]) {
            self.search.update(cx, |page, cx| page.release(&tree, cx));
        }
        if !is_shown(&[AnalyzeTab::Largest]) {
            self.largest.update(cx, |page, cx| page.release(&tree, cx));
        }
        if !is_shown(&[AnalyzeTab::Kinds, AnalyzeTab::Ages]) {
            self.summary.update(cx, |page, _| page.release(&tree));
        }
        if !self.is_shown {
            return;
        }
        match self.tab {
            AnalyzeTab::Search => self.search.update(cx, |page, cx| page.refresh(tree, cx)),
            AnalyzeTab::Largest => self.largest.update(cx, |page, cx| page.refresh(tree, cx)),
            AnalyzeTab::Kinds => self
                .summary
                .update(cx, |page, cx| page.refresh(View::Kinds, tree, cx)),
            AnalyzeTab::Ages => self
                .summary
                .update(cx, |page, cx| page.refresh(View::Ages, tree, cx)),
        }
    }

    fn open(&mut self, OpenFile(file): &OpenFile, cx: &mut Context<'_, Self>) {
        let Some(folder) = file.parent() else {
            return;
        };
        self.session.update(cx, |session, cx| {
            session.enter(folder, cx);
            session.select(Some(file.clone()), cx);
        });
        cx.emit(ShowInExplorer);
    }

    fn page(&self) -> AnyElement {
        match self.tab {
            AnalyzeTab::Search => self.search.clone().into_any_element(),
            AnalyzeTab::Largest => self.largest.clone().into_any_element(),
            AnalyzeTab::Kinds | AnalyzeTab::Ages => self.summary.clone().into_any_element(),
        }
    }
}

impl Focusable for Analyzer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.tab {
            AnalyzeTab::Search => self.search.focus_handle(cx),
            AnalyzeTab::Largest => self.largest.focus_handle(cx),
            AnalyzeTab::Kinds | AnalyzeTab::Ages => self.summary.focus_handle(cx),
        }
    }
}

impl Render for Analyzer {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        self.page()
    }
}
