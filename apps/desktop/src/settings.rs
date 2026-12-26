//! Configurações: aparência, leitura, idioma e sobre.

use gpui_kit::{
    AnyElement, App, Context, Div, ElementId, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window,
    assets::IconName,
    component::{h_flex, switch::Switch, v_flex},
    div, img,
};
use hectare_design::{
    ActiveDesign as _, Design, Failure, LOGO, Language, Mode, Part, Space, TextSize, ThemeError,
    ThemeProblem, Zoom,
    components::{Tone, button, notice_block, option_row, segmented, side_item},
};
use hectare_scan_ui::{Reader, reading_options};
use rust_i18n::t;
use std::path::PathBuf;

const CODE: &str = env!("CARGO_PKG_REPOSITORY");
const LICENSES: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/blob/main/docs/licencas.md");

/// Temas em uma linha. O resto passa para a linha de baixo.
const THEMES_IN_ROW: usize = 4;

/// Páginas do menu lateral.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Section {
    #[default]
    Look,
    Reading,
    Language,
    About,
}

/// Tela de configurações.
pub struct SettingsPage {
    section: Section,
    reader: Entity<Reader>,
    themes: Option<PathBuf>,
    _subscription: Subscription,
}

impl SettingsPage {
    pub fn new(
        reader: Entity<Reader>,
        themes: Option<PathBuf>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let subscription = cx.observe(&reader, |_, _, cx| cx.notify());
        Self {
            section: Section::default(),
            reader,
            themes,
            _subscription: subscription,
        }
    }

    fn menu(&self, cx: &mut Context<'_, Self>) -> Div {
        let sections = [
            ("section-look", t!("section.look"), Section::Look),
            ("section-reading", t!("section.reading"), Section::Reading),
            (
                "section-language",
                t!("section.language"),
                Section::Language,
            ),
            ("section-about", t!("section.about"), Section::About),
        ];
        let design = cx.design();
        let menu = v_flex()
            .h_full()
            .flex_shrink_0()
            .w(design.part(Part::Side))
            .p(design.space(Space::Small))
            .gap(design.space(Space::Hair))
            .border_r_1()
            .border_color(design.colors.divider)
            .bg(design.colors.panel);
        menu.children(sections.map(|(id, label, section)| {
            let choose = cx.listener(move |this, _, _, cx| {
                this.section = section;
                cx.notify();
            });
            side_item(id, label, section == self.section, choose, cx)
        }))
    }

    fn look(&self, cx: &App) -> Div {
        let design = cx.design();
        let library = design.library();
        let count = library.themes.len();
        let detail = match &self.themes {
            Some(folder) => t!("look.themes", count = count, path = folder.display()),
            None => t!("look.themes_only", count = count),
        };
        let modes = [
            (Mode::Light, "mode-light", t!("look.light")),
            (Mode::Dark, "mode-dark", t!("look.dark")),
        ];
        let failures = library.failures.iter().map(|failure| failed(failure, cx));
        v_flex()
            .w_full()
            .child(option_row(
                t!("look.theme"),
                Some(detail.into()),
                themes(design, cx),
                cx,
            ))
            .child(option_row(
                t!("look.mode"),
                None,
                segmented(
                    modes.map(|(mode, id, label)| (mode, ElementId::from(id), label.into())),
                    design.look.mode,
                    |mode, _, cx| Design::change(cx, |look| look.mode = mode),
                    cx,
                ),
                cx,
            ))
            .child(option_row(
                t!("look.zoom"),
                None,
                segmented(
                    Zoom::ALL.map(|zoom| {
                        let percent = zoom.percent();
                        let id = ElementId::from(("zoom", usize::from(percent)));
                        (zoom, id, format!("{percent}%").into())
                    }),
                    design.look.zoom,
                    |zoom, _, cx| Design::change(cx, |look| look.zoom = zoom),
                    cx,
                ),
                cx,
            ))
            .child(option_row(
                t!("look.animations"),
                Some(t!("look.animations_detail").into()),
                Switch::new("animations")
                    .checked(!cx.reduce_motion())
                    .accessibility_label(t!("look.animations"))
                    .on_change(|is_on, _, cx| {
                        Design::change(cx, |look| look.animations = Some(*is_on));
                    }),
                cx,
            ))
            .child(
                v_flex()
                    .pt(design.space(Space::Medium))
                    .gap(design.space(Space::Small))
                    .children(failures),
            )
    }
}

impl Render for SettingsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let menu = self.menu(cx);
        let content: AnyElement = match self.section {
            Section::About => about(cx).into_any_element(),
            Section::Look => page(t!("section.look").into(), self.look(cx), cx).into_any_element(),
            Section::Reading => {
                let options = reading_options(&self.reader, cx);
                page(t!("section.reading").into(), options, cx).into_any_element()
            }
            Section::Language => {
                page(t!("section.language").into(), language(cx), cx).into_any_element()
            }
        };
        h_flex()
            .size_full()
            .items_start()
            .child(menu)
            .child(content)
    }
}

fn page(title: SharedString, content: Div, cx: &App) -> impl IntoElement + use<> {
    let design = cx.design();
    v_flex()
        .id("settings-page")
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_y_scroll()
        .p(design.space(Space::Page))
        .text_size(design.text(TextSize::Page))
        .child(
            div()
                .text_size(design.text(TextSize::Title))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(content)
}

fn themes(design: &Design, cx: &App) -> Div {
    let themes = &design.library().themes;
    let chosen = themes
        .iter()
        .position(|entry| entry.id == design.look.theme)
        .or_else(|| {
            let default = hectare_design::DEFAULT_THEME;
            themes.iter().position(|entry| entry.id == default)
        })
        .unwrap_or_default();
    let options: Vec<_> = themes
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let id = ElementId::from(SharedString::from(format!("theme-{}", entry.id)));
            (index, id, design.theme_name(&entry.theme))
        })
        .collect();
    v_flex()
        .items_end()
        .gap(design.space(Space::Small))
        .children(options.chunks(THEMES_IN_ROW).map(|row| {
            let ids: Vec<_> = themes.iter().map(|entry| entry.id.clone()).collect();
            segmented(
                row.iter().cloned(),
                chosen,
                move |index, _, cx| {
                    if let Some(id) = ids.get(index) {
                        Design::change(cx, |look| look.theme.clone_from(id));
                    }
                },
                cx,
            )
        }))
}

fn failed(failure: &Failure, cx: &App) -> Div {
    let title = t!("theme.failed", file = failure.file);
    let problem = explain(&failure.error);
    let detail = format!("{problem} {}", t!("theme.kept"));
    notice_block(Tone::Warning, IconName::TriangleAlert, title, detail, cx)
}

fn explain(error: &ThemeError) -> String {
    let problem = match &error.problem {
        ThemeProblem::OpenQuote => t!("theme.open_quote"),
        ThemeProblem::Comma => t!("theme.comma"),
        ThemeProblem::Syntax => t!("theme.syntax"),
        ThemeProblem::UnknownField(name) => t!("theme.unknown_field", name = name),
        ThemeProblem::MissingField(name) => t!("theme.missing_field", name = name),
        ThemeProblem::InvalidColor(value) => t!("theme.invalid_color", value = value),
        ThemeProblem::WrongValue => t!("theme.wrong_value"),
        ThemeProblem::OutOfRange(name) => t!("theme.out_of_range", name = name),
        ThemeProblem::Unreadable => t!("theme.unreadable"),
    };
    match error.line {
        Some(line) => t!("theme.line", line = line, problem = problem).into_owned(),
        None => problem.into_owned(),
    }
}

fn language(cx: &App) -> Div {
    let design = cx.design();
    let options = Language::ALL.map(|language| {
        let id = ElementId::from(SharedString::from(format!("language-{}", language.code())));
        (language, id, language.name().into())
    });
    v_flex().w_full().child(option_row(
        t!("section.language"),
        None,
        segmented(
            options,
            design.look.language,
            |language, _, cx| Design::change(cx, |look| look.language = language),
            cx,
        ),
        cx,
    ))
}

fn about(cx: &App) -> Div {
    let design = cx.design();
    let link = |id: &'static str, label: SharedString, url: &'static str| {
        button(id, label, cx).on_click(move |_, _, cx| cx.open_url(url))
    };
    v_flex()
        .flex_1()
        .h_full()
        .items_center()
        .justify_center()
        .gap(design.space(Space::Small))
        .text_size(design.text(TextSize::Page))
        .child(img(LOGO).size(design.part(Part::Emblem)))
        .child(
            div()
                .text_size(design.text(TextSize::Title))
                .font_weight(FontWeight::BOLD)
                .child(format!("{} {}", crate::NAME, env!("CARGO_PKG_VERSION"))),
        )
        .child(t!("about.purpose").into_owned())
        .child(
            div()
                .text_color(design.colors.muted)
                .child(t!("about.privacy").into_owned()),
        )
        .child(
            h_flex()
                .gap(design.space(Space::Medium))
                .child(link("open-code", t!("about.code").into(), CODE))
                .child(link("open-licenses", t!("about.licenses").into(), LICENSES)),
        )
}
