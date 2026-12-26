//! A janela: barra do topo, abas e a tela de cada momento.

use crate::{
    preferences::{Damage, Preferences, Save, Store},
    settings::SettingsPage,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Render, Styled as _,
    Subscription, Task, Window, actions,
    assets::IconName,
    component::{h_flex, v_flex},
    div,
};
use hectare_analyze_ui::{AnalyzeTab, Analyzer, ShowInExplorer};
use hectare_core::ItemPath;
use hectare_design::{
    ActiveDesign as _, Design, Part, Space, TextSize,
    components::{TabState, Tone, button, notice_band, tab},
    watch_themes,
};
use hectare_explore_ui::{
    Explorer, PreferencesChanged, SearchFolder, chart_controls, selection_bar,
};
use hectare_scan_ui::{
    Home, IssuesPage, Reader, ReaderEvent, progress_band, reading_hint, reading_notice,
};
use hectare_session::{Content, Session};
use rust_i18n::t;

mod bar;
#[cfg(test)]
mod tests;

actions!(
    hectare,
    [
        /// Lê de novo o que está aberto.
        ReadAgain,
        /// Para a leitura.
        CancelReading,
        /// Abre as configurações.
        OpenSettings,
        /// Sai das configurações.
        GoBack,
        /// Abre a busca, com o cursor no nome.
        OpenSearch,
    ]
);

const WINDOW: &str = "Hectare";

/// Liga os atalhos da janela.
pub fn bind_keys(cx: &mut App) {
    let (settings, search) = if cfg!(target_os = "macos") {
        ("cmd-,", "cmd-f")
    } else {
        ("ctrl-,", "ctrl-f")
    };
    cx.bind_keys([
        KeyBinding::new("f5", ReadAgain, Some(WINDOW)),
        KeyBinding::new("shift-f5", CancelReading, Some(WINDOW)),
        KeyBinding::new(settings, OpenSettings, Some(WINDOW)),
        KeyBinding::new(search, OpenSearch, Some(WINDOW)),
        KeyBinding::new("escape", GoBack, Some(WINDOW)),
    ]);
    hectare_explore_ui::bind_keys(cx);
    hectare_analyze_ui::bind_keys(cx);
}

/// Telas da janela.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Home,
    Explore,
    /// Uma das telas do [`Analyzer`].
    Analyze,
    Issues,
    Settings,
}

/// Conteúdo da janela.
pub struct Main {
    page: Page,
    /// Para onde voltar ao sair das configurações.
    previous: Page,
    session: Entity<Session>,
    reader: Entity<Reader>,
    home: Entity<Home>,
    explorer: Entity<Explorer>,
    analyzer: Entity<Analyzer>,
    issues: Entity<IssuesPage>,
    settings: Entity<SettingsPage>,
    focus: FocusHandle,
    store: Store,
    damage: Option<Damage>,
    saving: Task<()>,
    _themes: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl Main {
    pub fn new(store: Store, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let session = cx.new(|_| Session::default());
        let reading = store.preferences().reading.clone();
        let reader = cx.new(|cx| Reader::new(session.clone(), reading, cx));
        let explore = store.preferences().explore;
        let explorer = cx.new(|cx| Explorer::new(session.clone(), explore, window, cx));
        let analyzer = cx.new(|cx| Analyzer::new(session.clone(), window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&reader, window, |this, _, event, window, cx| match event {
                ReaderEvent::Started => this.show(Page::Explore, window, cx),
                ReaderEvent::PreferencesChanged => this.save(cx),
            }),
            cx.observe_in(&reader, window, |this, _, window, cx| {
                this.leave_empty_page(window, cx);
                cx.notify();
            }),
            cx.observe(&session, |_, _, cx| cx.notify()),
            // O rodapé e a aba ativa vêm dela.
            cx.observe(&analyzer, |_, _, cx| cx.notify()),
            cx.subscribe_in(
                &analyzer,
                window,
                |this, _, _: &ShowInExplorer, window, cx| {
                    this.show(Page::Explore, window, cx);
                },
            ),
            // Os botões do gráfico ficam na linha das abas.
            cx.subscribe(&explorer, |this, _, _: &PreferencesChanged, cx| {
                this.save(cx);
                cx.notify();
            }),
            cx.observe_global::<Design>(|this, cx| {
                this.save(cx);
                cx.notify();
            }),
            // Uma escolha feita logo antes de fechar também é guardada.
            cx.on_app_quit(|this, _| std::mem::replace(&mut this.saving, Task::ready(()))),
        ];
        let themes = store.themes_folder();
        let this = Self {
            page: Page::Home,
            previous: Page::Home,
            home: cx.new(|cx| Home::new(reader.clone(), cx)),
            explorer,
            analyzer,
            issues: cx.new(|cx| IssuesPage::new(reader.clone(), cx)),
            settings: cx.new(|cx| SettingsPage::new(reader.clone(), themes.clone(), cx)),
            session,
            reader,
            focus: cx.focus_handle(),
            damage: store.damage().cloned(),
            store,
            saving: Task::ready(()),
            _themes: themes.map(|folder| watch_themes(folder, cx)),
            _subscriptions: subscriptions,
        };
        window.focus(&this.focus, cx);
        this
    }

    fn show(&mut self, page: Page, window: &mut Window, cx: &mut Context<'_, Self>) {
        if page == self.page {
            return;
        }
        if page == Page::Settings {
            self.previous = self.page;
        }
        self.page = page;
        self.analyzer.update(cx, |analyzer, cx| {
            analyzer.set_shown(page == Page::Analyze, cx);
        });
        // O elemento que tinha o foco saiu da tela, e sem foco os atalhos param.
        let focus = match page {
            Page::Explore => self.explorer.focus_handle(cx),
            Page::Analyze => self.analyzer.focus_handle(cx),
            Page::Home | Page::Issues | Page::Settings => self.focus.clone(),
        };
        window.focus(&focus, cx);
        if page == Page::Home {
            self.reader.update(cx, Reader::refresh_disks);
        }
        cx.notify();
    }

    /// Volta ao início se o lugar não abriu e não há o que mostrar.
    fn leave_empty_page(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.has_content(cx) {
            return;
        }
        match self.page {
            Page::Explore | Page::Analyze | Page::Issues => self.show(Page::Home, window, cx),
            Page::Settings => self.previous = Page::Home,
            Page::Home => {}
        }
    }

    fn has_content(&self, cx: &App) -> bool {
        !matches!(self.session.read(cx).content(), Content::Empty)
    }

    /// Durante a leitura, uma resposta pela metade enganaria.
    fn can_analyze(&self, cx: &App) -> bool {
        matches!(self.session.read(cx).content(), Content::Ready(_))
            && !self.reader.read(cx).is_reading()
    }

    /// Mostra uma das telas de análise.
    fn analyze(&mut self, tab: AnalyzeTab, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.can_analyze(cx) {
            self.analyzer
                .update(cx, |analyzer, cx| analyzer.show(tab, window, cx));
            self.show(Page::Analyze, window, cx);
        }
    }

    /// Abre a busca. Quem está em uma pasta começa por ela.
    fn search(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        match self.page {
            Page::Explore => {
                let folder = self.session.read(cx).folder().clone();
                self.search_in(folder, window, cx);
            }
            Page::Analyze | Page::Issues => self.analyze(AnalyzeTab::Search, window, cx),
            Page::Home | Page::Settings => {}
        }
    }

    fn search_in(&mut self, folder: ItemPath, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.can_analyze(cx) {
            self.analyzer
                .update(cx, |analyzer, cx| analyzer.search_in(folder, window, cx));
            self.show(Page::Analyze, window, cx);
        }
    }

    fn go_back(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.page == Page::Settings {
            self.show(self.previous, window, cx);
        }
    }

    fn save(&mut self, cx: &mut Context<'_, Self>) {
        let preferences = Preferences {
            look: cx.design().look.clone(),
            reading: self.reader.read(cx).preferences().clone(),
            explore: self.explorer.read(cx).preferences(cx),
        };
        let Some(save) = self.store.change(preferences) else {
            return;
        };
        // Uma gravação espera a outra, para a última escolha ficar por último.
        let before = std::mem::replace(&mut self.saving, Task::ready(()));
        self.saving = cx.background_spawn(async move {
            before.await;
            // Sem poder gravar, a escolha vale até o programa fechar.
            let _ = Save::run(save);
        });
    }

    fn read_again(&self, cx: &mut Context<'_, Self>) {
        if !self.reader.read(cx).is_reading() {
            self.reader.update(cx, Reader::read_again);
        }
    }

    fn cancel(&self, cx: &mut Context<'_, Self>) {
        self.reader.update(cx, Reader::cancel);
    }

    fn tabs(&self, cx: &mut Context<'_, Self>) -> Div {
        let design = cx.design();
        let language = design.look.language;
        let errors = match self.reader.read(cx).issue_count() {
            0 => t!("tab.issues"),
            count => t!("tab.issues_count", count = language.count(count)),
        };
        let row = h_flex()
            .w_full()
            .flex_shrink_0()
            .h(design.part(Part::Tabs))
            .px(design.space(Space::Small))
            .border_b_1()
            .border_color(design.colors.divider);
        let analyses = [
            ("tab-search", t!("tab.search"), AnalyzeTab::Search),
            ("tab-largest", t!("tab.largest"), AnalyzeTab::Largest),
            ("tab-kinds", t!("tab.kinds"), AnalyzeTab::Kinds),
            ("tab-ages", t!("tab.ages"), AnalyzeTab::Ages),
        ];
        let (shown, can_analyze) = (self.analyzer.read(cx).tab(), self.can_analyze(cx));
        let analyses = analyses.map(|(id, label, page)| {
            let state = match shown {
                Some(shown) if shown == page => TabState::Active,
                _ if can_analyze => TabState::Idle,
                _ => TabState::Disabled,
            };
            let show = cx.listener(move |this, _, window, cx| this.analyze(page, window, cx));
            tab(id, label, state, show, cx)
        });
        let page_tab = |id, label, page| {
            let state = if page == self.page {
                TabState::Active
            } else {
                TabState::Idle
            };
            let show = cx.listener(move |this, _, window, cx| this.show(page, window, cx));
            tab(id, label, state, show, cx)
        };
        let explore = page_tab("tab-explore", t!("tab.explore"), Page::Explore);
        let issues = page_tab("tab-issues", errors, Page::Issues);
        let controls = (self.page == Page::Explore).then(|| chart_controls(&self.explorer, cx));
        row.child(explore)
            .children(analyses)
            .child(issues)
            .child(div().flex_1())
            .children(controls)
    }

    /// Avisa que as preferências voltaram ao padrão.
    fn damage_notice(&self, cx: &mut Context<'_, Self>) -> Option<Div> {
        let damage = self.damage.as_ref()?;
        let detail = match &damage.backup {
            Some(backup) => t!("damage.with_backup", path = backup.display()),
            None => t!("damage.without_backup"),
        };
        let close = button("close-damage", t!("damage.close"), cx).on_click(cx.listener(
            |this, _, _, cx| {
                this.damage = None;
                cx.notify();
            },
        ));
        Some(notice_band(
            Tone::Warning,
            IconName::TriangleAlert,
            t!("damage.title"),
            detail,
            close,
            cx,
        ))
    }

    fn page(&self) -> AnyElement {
        match self.page {
            Page::Home => self.home.clone().into_any_element(),
            Page::Explore => self.explorer.clone().into_any_element(),
            Page::Analyze => self.analyzer.clone().into_any_element(),
            Page::Issues => self.issues.clone().into_any_element(),
            Page::Settings => self.settings.clone().into_any_element(),
        }
    }
}

impl Render for Main {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let bar = self.bar(cx);
        let is_open = matches!(self.page, Page::Explore | Page::Analyze | Page::Issues);
        let tabs = is_open.then(|| self.tabs(cx));
        let band = is_open.then(|| progress_band(&self.reader, &self.session, cx));
        let notice = (self.page != Page::Settings).then(|| reading_notice(&self.reader, cx));
        let damage = self.damage_notice(cx);
        let footer = match self.page {
            Page::Explore => Some(selection_bar(
                &self.session,
                reading_hint(&self.reader, cx),
                cx,
            )),
            Page::Analyze => Some(self.analyzer.read(cx).footer(cx)),
            Page::Home | Page::Issues | Page::Settings => None,
        };
        let design = cx.design();
        v_flex()
            .size_full()
            .key_context(WINDOW)
            .track_focus(&self.focus)
            .bg(design.colors.background)
            .text_color(design.colors.text)
            .font_family(design.font.clone())
            .text_size(design.text(TextSize::Body))
            .on_action(cx.listener(|this, _: &ReadAgain, _, cx| this.read_again(cx)))
            .on_action(cx.listener(|this, _: &CancelReading, _, cx| this.cancel(cx)))
            .on_action(cx.listener(|this, _: &OpenSettings, window, cx| {
                this.show(Page::Settings, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenSearch, window, cx| this.search(window, cx)))
            .on_action(cx.listener(|this, SearchFolder(folder), window, cx| {
                this.search_in(folder.clone(), window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoBack, window, cx| this.go_back(window, cx)))
            .child(bar)
            .children(tabs)
            .children(band.flatten())
            .children(damage)
            .children(notice.flatten())
            .child(div().flex_1().min_h_0().w_full().child(self.page()))
            .children(footer)
    }
}
