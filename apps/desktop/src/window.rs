//! A janela: barra do topo, abas e a tela de cada momento.

use crate::{
    preferences::{Damage, Preferences, Save, Store},
    settings::SettingsPage,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Render, Styled as _,
    Subscription, Task, Window, actions, assets::IconName, component::v_flex, div,
};
use hectare_analyze_ui::{AnalyzeTab, Analyzer, ShowInExplorer};
use hectare_core::ItemPath;
use hectare_design::{
    ActiveDesign as _, Design, TextSize,
    components::{Tone, button, footer, notice_band},
    watch_themes,
};
use hectare_explore_ui::{Explorer, PreferencesChanged, ReadFolder, SearchFolder, selection_bar};
use hectare_ops_ui::{Cleaner, CleanerEvent, cleanup_buttons};
use hectare_scan_ui::{
    Home, IssuesPage, Reader, ReaderEvent, progress_band, reading_hint, reading_notice,
};
use hectare_session::{
    AddToCleanup, Content, OpenCleanup, RevealItem, Session, ShowReadings, ToggleCleanup,
    ToggleSelected,
};
use hectare_snapshot::Library;
use hectare_snapshot_ui::{
    CompareWithNow, Comparer, ComparerEvent, ReadNow, SavedPage, Shelf, dated_notice,
};
use rust_i18n::t;

mod bar;
mod cleanup;
mod readings;
mod tabs;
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
        /// Sai das configurações, da limpeza ou das leituras salvas.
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
    hectare_ops_ui::bind_keys(cx);
    hectare_snapshot_ui::bind_keys(cx);
}

/// Telas da janela.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Home,
    Explore,
    /// Uma das telas do [`Analyzer`].
    Analyze,
    Issues,
    /// O que mudou entre duas datas.
    Compare,
    Cleanup,
    /// As leituras salvas neste computador.
    Saved,
    Settings,
}

/// Conteúdo da janela.
pub struct Main {
    page: Page,
    /// Para onde voltar ao sair das configurações.
    previous: Page,
    /// Para onde voltar ao sair da limpeza.
    before_cleanup: Page,
    /// Para onde voltar ao sair das leituras salvas.
    before_saved: Page,
    /// A próxima leitura foi pedida pela tela Comparar, e volta para ela.
    is_for_compare: bool,
    session: Entity<Session>,
    reader: Entity<Reader>,
    home: Entity<Home>,
    explorer: Entity<Explorer>,
    analyzer: Entity<Analyzer>,
    issues: Entity<IssuesPage>,
    cleaner: Entity<Cleaner>,
    comparer: Entity<Comparer>,
    saved: Entity<SavedPage>,
    settings: Entity<SettingsPage>,
    focus: FocusHandle,
    store: Store,
    damage: Option<Damage>,
    saving: Task<()>,
    _themes: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl Main {
    /// Monta a janela. `library` é onde as leituras salvas ficam.
    pub fn new(
        store: Store,
        library: Option<Library>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let session = cx.new(|_| Session::default());
        let reading = store.preferences().reading.clone();
        let reader = cx.new(|cx| Reader::new(session.clone(), reading, cx));
        let explore = store.preferences().explore;
        let explorer = cx.new(|cx| Explorer::new(session.clone(), explore, window, cx));
        let analyzer = cx.new(|cx| Analyzer::new(session.clone(), window, cx));
        // As preferências do próprio programa também não podem ser apagadas.
        let own = Vec::from_iter(store.folder());
        let cleaner = cx.new(|cx| Cleaner::new(session.clone(), own, window, cx));
        let shelf = cx.new(|cx| Shelf::new(readings::links(library, &reader), cx));
        let comparer = cx.new(|cx| Comparer::new(session.clone(), shelf.clone(), window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&reader, window, |this, _, event, window, cx| match event {
                ReaderEvent::Started => this.show_reading(window, cx),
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
            cx.observe(&cleaner, |this, cleaner, cx| {
                // Da conferência até o fim, o que foi mostrado não pode mudar.
                let is_busy = cleaner.read(cx).is_busy();
                this.reader
                    .update(cx, |reader, cx| reader.hold(is_busy, cx));
                cx.notify();
            }),
            cx.subscribe_in(&cleaner, window, |this, _, event, window, cx| match event {
                CleanerEvent::Explore => this.show(Page::Explore, window, cx),
                CleanerEvent::Cleaned => this.reader.update(cx, Reader::refresh_disks),
            }),
            cx.subscribe(&shelf, |this, _, event, cx| this.open_saved(event, cx)),
            cx.observe(&comparer, |_, _, cx| cx.notify()),
            cx.subscribe_in(
                &comparer,
                window,
                |this, _, event, window, cx| match event {
                    ComparerEvent::Explore => this.show(Page::Explore, window, cx),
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
            before_cleanup: Page::Explore,
            before_saved: Page::Home,
            is_for_compare: false,
            home: cx.new(|cx| Home::new(reader.clone(), cx)),
            explorer,
            analyzer,
            issues: cx.new(|cx| IssuesPage::new(reader.clone(), cx)),
            cleaner,
            comparer,
            saved: cx.new(|cx| SavedPage::new(shelf, cx)),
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
        if page == Page::Home {
            // O que for aberto daqui em diante é outro pedido.
            self.is_for_compare = false;
        }
        self.page = page;
        self.analyzer.update(cx, |analyzer, cx| {
            analyzer.set_shown(page == Page::Analyze, cx);
        });
        self.comparer.update(cx, |comparer, cx| {
            comparer.set_shown(page == Page::Compare, cx);
        });
        // O elemento que tinha o foco saiu da tela, e sem foco os atalhos param.
        let focus = match page {
            Page::Explore => self.explorer.focus_handle(cx),
            Page::Analyze => self.analyzer.focus_handle(cx),
            Page::Cleanup => self.cleaner.focus_handle(cx),
            Page::Compare => self.comparer.focus_handle(cx),
            Page::Saved => self.saved.focus_handle(cx),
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
            Page::Explore | Page::Analyze | Page::Issues | Page::Compare | Page::Cleanup => {
                self.show(Page::Home, window, cx);
            }
            Page::Settings => self.previous = Page::Home,
            Page::Saved => self.before_saved = Page::Home,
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
            Page::Analyze | Page::Issues | Page::Compare => {
                self.analyze(AnalyzeTab::Search, window, cx);
            }
            Page::Home | Page::Cleanup | Page::Saved | Page::Settings => {}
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
        match self.page {
            Page::Settings => self.show(self.previous, window, cx),
            Page::Cleanup if self.cleaner.read(cx).can_leave() => {
                self.show(self.before_cleanup, window, cx);
            }
            Page::Saved => self.show(self.before_saved, window, cx),
            _ => {}
        }
    }

    /// Uma das telas com abas, sobre o lugar aberto.
    const fn is_place_page(&self) -> bool {
        matches!(
            self.page,
            Page::Explore | Page::Analyze | Page::Issues | Page::Compare
        )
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

    fn read_again(&mut self, cx: &mut Context<'_, Self>) {
        // Uma leitura agora trocaria a árvore no meio da limpeza.
        let is_cleaning = self.page == Page::Cleanup || self.cleaner.read(cx).is_busy();
        if !self.reader.read(cx).is_reading() && !is_cleaning {
            self.is_for_compare = self.page == Page::Compare;
            self.reader.update(cx, Reader::read_again);
        }
    }

    fn cancel(&self, cx: &mut Context<'_, Self>) {
        self.reader.update(cx, Reader::cancel);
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
            Page::Compare => self.comparer.clone().into_any_element(),
            Page::Cleanup => self.cleaner.clone().into_any_element(),
            Page::Saved => self.saved.clone().into_any_element(),
            Page::Settings => self.settings.clone().into_any_element(),
        }
    }
}

impl Render for Main {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let bar = self.bar(cx);
        let is_open = self.is_place_page();
        let tabs = is_open.then(|| self.tabs(cx));
        let band = is_open.then(|| progress_band(&self.reader, cx));
        let dated = is_open.then(|| dated_notice(&self.session, cx));
        let has_notices = !matches!(self.page, Page::Settings | Page::Saved);
        let notice = has_notices.then(|| reading_notice(&self.reader, cx));
        let damage = self.damage_notice(cx);
        let refused =
            has_notices.then(|| self.cleaner.update(cx, |cleaner, cx| cleaner.notice(cx)));
        let footer = match self.page {
            Page::Explore => Some(selection_bar(
                &self.session,
                reading_hint(&self.reader, cx),
                cx,
            )),
            Page::Analyze => Some(self.analyzer.read(cx).footer(cx)),
            Page::Issues => Some(footer(cx).justify_end()),
            Page::Compare => Some(self.comparer.update(cx, |page, cx| page.footer(cx))),
            Page::Home | Page::Cleanup | Page::Saved | Page::Settings => None,
        };
        let footer = footer.map(|footer| {
            let selected = self.selected(cx);
            footer.children(cleanup_buttons(&self.session, selected, cx))
        });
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
            .on_action(cx.listener(|this, ReadFolder(folder), _, cx| {
                this.reader
                    .update(cx, |reader, cx| reader.reread(folder.clone(), cx));
            }))
            .on_action(cx.listener(|this, _: &OpenCleanup, window, cx| {
                this.open_cleanup(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleSelected, _, cx| {
                this.toggle_cleanup(this.selected(cx), cx);
            }))
            .on_action(cx.listener(|this, ToggleCleanup(item), _, cx| {
                this.toggle_cleanup(Some(item.clone()), cx);
            }))
            .on_action(cx.listener(|this, AddToCleanup(items), _, cx| {
                this.cleaner
                    .update(cx, |cleaner, cx| cleaner.add(items, cx));
            }))
            .on_action(cx.listener(|this, RevealItem(item), _, cx| this.reveal(item, cx)))
            .on_action(cx.listener(|this, _: &ShowReadings, window, cx| {
                this.show_saved(window, cx);
            }))
            .on_action(cx.listener(|this, _: &CompareWithNow, _, cx| {
                this.compare_with_now(cx);
            }))
            .on_action(cx.listener(|this, _: &ReadNow, _, cx| this.read_again(cx)))
            .on_action(cx.listener(|this, _: &GoBack, window, cx| this.go_back(window, cx)))
            .child(bar)
            .children(tabs)
            .children(band.flatten())
            .children(dated.flatten())
            .children(damage)
            .children(notice.flatten())
            .children(refused.flatten())
            .child(div().flex_1().min_h_0().w_full().child(self.page()))
            .children(footer)
    }
}
