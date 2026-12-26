//! A janela: barra do topo, abas e a tela de cada momento.

use crate::{
    preferences::{Damage, Preferences, Save, Store},
    settings::SettingsPage,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FocusHandle, Focusable as _,
    FontWeight, InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, Task, Window, actions,
    assets::IconName,
    component::{Disableable as _, Icon, TitleBar, button::Button, h_flex, v_flex},
    div, img,
};
use hectare_design::{
    ActiveDesign as _, Design, LOGO, Part, Space, TextSize,
    components::{BarButton, Tone, bar_button, bar_icon_button, button, notice_band, tab},
    watch_themes,
};
use hectare_explore_ui::{Explorer, PreferencesChanged, breadcrumb, chart_controls, selection_bar};
use hectare_scan_ui::{
    Home, IssuesPage, Reader, ReaderEvent, progress_band, reading_hint, reading_notice,
};
use hectare_session::{Content, Session};
use rust_i18n::t;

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
    ]
);

const WINDOW: &str = "Hectare";

/// Liga os atalhos da janela.
pub fn bind_keys(cx: &mut App) {
    let settings = if cfg!(target_os = "macos") {
        "cmd-,"
    } else {
        "ctrl-,"
    };
    cx.bind_keys([
        KeyBinding::new("f5", ReadAgain, Some(WINDOW)),
        KeyBinding::new("shift-f5", CancelReading, Some(WINDOW)),
        KeyBinding::new(settings, OpenSettings, Some(WINDOW)),
        KeyBinding::new("escape", GoBack, Some(WINDOW)),
    ]);
    hectare_explore_ui::bind_keys(cx);
}

/// Telas da janela.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Home,
    Explore,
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
        // O elemento que tinha o foco saiu da tela, e sem foco os atalhos param.
        let focus = match page {
            Page::Explore => self.explorer.focus_handle(cx),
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
            Page::Explore | Page::Issues => self.show(Page::Home, window, cx),
            Page::Settings => self.previous = Page::Home,
            Page::Home => {}
        }
    }

    fn has_content(&self, cx: &App) -> bool {
        !matches!(self.session.read(cx).content(), Content::Empty)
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

    fn bar(&self, cx: &mut Context<'_, Self>) -> TitleBar {
        let design = cx.design();
        let colors = design.colors;
        let place = match self.page {
            Page::Home => None,
            Page::Settings => Some(
                div()
                    .child(t!("settings.title").into_owned())
                    .into_any_element(),
            ),
            Page::Explore | Page::Issues => {
                let this = cx.weak_entity();
                let go_home = move |window: &mut Window, cx: &mut App| {
                    // Só falha se a janela já fechou.
                    let _ = this.update(cx, |this, cx| this.show(Page::Home, window, cx));
                };
                Some(breadcrumb(&self.session, go_home, cx).into_any_element())
            }
        };
        TitleBar::new()
            .h(design.part(Part::Bar))
            .bg(colors.bar)
            .border_color(colors.bar_border)
            .text_color(colors.bar_text)
            .child(
                h_flex()
                    .size_full()
                    .min_w_0()
                    .gap(design.space(Space::Medium))
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .gap(design.space(Space::Small))
                            .text_size(design.text(TextSize::Brand))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(img(LOGO).size(design.part(Part::Logo)))
                            .child(crate::NAME),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(design.text(TextSize::Body))
                            .children(place),
                    )
                    .children(self.bar_action(cx))
                    .child(self.settings_button(cx)),
            )
    }

    fn settings_button(&self, cx: &mut Context<'_, Self>) -> Button {
        let label = t!("settings.title");
        bar_icon_button("open-settings", IconName::Settings, label, cx)
            .on_click(cx.listener(|this, _, window, cx| this.show(Page::Settings, window, cx)))
    }

    /// Ação da barra que depende da tela.
    fn bar_action(&self, cx: &mut Context<'_, Self>) -> Option<Button> {
        let back = |label: SharedString, cx: &App| {
            bar_button("back", BarButton::Outlined, cx)
                .icon(Icon::new(IconName::ArrowLeft))
                .label(label)
        };
        let reader = self.reader.read(cx);
        let action = match self.page {
            Page::Settings => back(t!("settings.back").into(), cx)
                .on_click(cx.listener(|this, _, window, cx| this.go_back(window, cx))),
            Page::Home => {
                let place = self.session.read(cx).place()?;
                back(place.name.clone(), cx)
                    .accessibility_label(t!("bar.back_to", name = place.name))
                    .on_click(
                        cx.listener(|this, _, window, cx| this.show(Page::Explore, window, cx)),
                    )
            }
            Page::Explore | Page::Issues if reader.is_reading() => {
                bar_button("cancel", BarButton::Outlined, cx)
                    .icon(Icon::new(IconName::CircleX))
                    .label(t!("bar.cancel"))
                    .disabled(reader.is_cancelling())
                    .on_click(cx.listener(|this, _, _, cx| this.cancel(cx)))
            }
            Page::Explore | Page::Issues => bar_button("read-again", BarButton::Plain, cx)
                .icon(Icon::new(IconName::RefreshCw))
                .label(t!("bar.read_again"))
                .on_click(cx.listener(|this, _, _, cx| this.read_again(cx))),
        };
        Some(action)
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
        let tabs = [
            ("tab-explore", t!("tab.explore"), Page::Explore),
            ("tab-issues", errors, Page::Issues),
        ];
        let tabs = tabs.map(|(id, label, page)| {
            let show = cx.listener(move |this, _, window, cx| this.show(page, window, cx));
            tab(id, label, page == self.page, show, cx)
        });
        let controls = (self.page == Page::Explore).then(|| chart_controls(&self.explorer, cx));
        row.children(tabs).child(div().flex_1()).children(controls)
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
            Page::Issues => self.issues.clone().into_any_element(),
            Page::Settings => self.settings.clone().into_any_element(),
        }
    }
}

impl Render for Main {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let bar = self.bar(cx);
        let is_open = matches!(self.page, Page::Explore | Page::Issues);
        let tabs = is_open.then(|| self.tabs(cx));
        let band = is_open.then(|| progress_band(&self.reader, &self.session, cx));
        let notice = (self.page != Page::Settings).then(|| reading_notice(&self.reader, cx));
        let damage = self.damage_notice(cx);
        let footer = (self.page == Page::Explore)
            .then(|| selection_bar(&self.session, reading_hint(&self.reader, cx), cx));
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
