//! O desenho da aba Comparar.

use super::{Comparer, pickers::file_button};
use crate::{
    actions::{CompareWithNow, ReadNow},
    changes::{Failure, KINDS, Shown, View},
    list::Layout,
    shelf::read_text,
};
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, Focusable as _, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, Styled as _, TestSupportExt as _,
    Window,
    assets::IconName,
    component::{
        Disableable as _, Icon,
        button::{Button, ButtonVariants as _},
        h_flex, v_flex,
    },
    div,
    prelude::FluentBuilder as _,
};
use hectare_core::ByteSize;
use hectare_design::{
    ActiveDesign as _, Language, Space, TextSize,
    components::{Tone, button, chip, empty_state, notice_block, primary_button, segmented},
};
use hectare_session::Content;
use hectare_snapshot::Change;
use rust_i18n::t;

const DAY: i64 = 86_400;

/// Escolha entre pastas, arquivos e gráfico, para a linha das abas.
pub fn view_controls(comparer: &Entity<Comparer>, cx: &App) -> Option<Div> {
    let state = comparer.read(cx);
    state.sides(&state.readings(cx), cx)?;
    let views = [
        (View::Folders, "view-folders", t!("view.folders")),
        (View::Files, "view-files", t!("view.files")),
        (View::Treemap, "view-treemap", t!("view.treemap")),
    ]
    .map(|(value, id, label)| (value, id.into(), label.into()));
    let comparer = comparer.clone();
    let choose = move |view, _: &mut Window, cx: &mut App| {
        comparer.update(cx, |comparer, cx| comparer.show(view, cx));
    };
    Some(segmented(views, state.view, choose, cx).flex_shrink_0())
}

/// Quanto tempo há entre as duas datas.
fn span(seconds: i64, sizes: [String; 2]) -> SharedString {
    let [before, after] = sizes;
    match seconds / DAY {
        ..=0 => t!("change.span.day", before = before, after = after),
        1 => t!("change.span.one", before = before, after = after),
        days => t!(
            "change.span.many",
            before = before,
            after = after,
            days = days
        ),
    }
    .into()
}

impl Comparer {
    /// O que cresceu ou diminuiu, em uma frase.
    fn headline(&self, shown: &Shown, language: Language, cx: &App) -> SharedString {
        let row = shown.compared.comparison.row(shown.item);
        let size = language.size(ByteSize::new(row.difference.unsigned_abs()));
        let is_disk = self.session.read(cx).disk().is_some()
            || shown.compared.before.info.details.volume.space.is_some();
        let name = match shown.folder.is_root() {
            true if is_disk => t!("headline.disk"),
            true => t!("headline.place"),
            false => t!(
                "headline.folder",
                name = String::from_utf8_lossy(shown.folder.name())
            ),
        };
        match row.change {
            Change::New | Change::Grew => t!("headline.grew", name = name, size = size),
            Change::Shrank | Change::Gone => t!("headline.shrank", name = name, size = size),
            Change::Same => t!("headline.same", name = name),
            Change::Unknown => t!("headline.unknown", name = name),
        }
        .into()
    }

    fn summary(&self, shown: &Shown, cx: &App) -> Div {
        let design = cx.design();
        let language = design.look.language;
        let (compared, item) = (&shown.compared, shown.item);
        let taken = |side: &crate::changes::Side| side.info.details.taken.unix();
        let sizes = [
            language.size(compared.comparison.size_before(item)),
            language.size(compared.comparison.size_after(item)),
        ];
        v_flex()
            .gap(design.space(Space::Hair))
            .child(
                div()
                    .text_size(design.text(TextSize::Title))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.headline(shown, language, cx)),
            )
            .child(div().text_color(design.colors.muted).child(span(
                taken(&compared.after) - taken(&compared.before),
                sizes,
            )))
    }

    /// Avisos de que os números podem enganar.
    fn doubts(shown: &Shown, cx: &App) -> Vec<AnyElement> {
        let compared = &shown.compared;
        let mut doubts = Vec::new();
        if compared.before.info.is_other_disk(&compared.after.info) {
            doubts.push(("doubt-disk", t!("doubt.disk"), t!("doubt.disk_detail")));
        }
        let is_unknown = compared.comparison.row(shown.item).change == Change::Unknown;
        if is_unknown || compared.comparison.has_unknown(shown.item) {
            doubts.push((
                "doubt-unread",
                t!("doubt.unread"),
                t!("doubt.unread_detail"),
            ));
        }
        doubts
            .into_iter()
            .map(|(id, title, detail)| {
                let icon = IconName::TriangleAlert;
                let block = notice_block(Tone::Warning, icon, title, detail, cx);
                div()
                    .id(id)
                    .test_support()
                    .w_full()
                    .child(block)
                    .into_any_element()
            })
            .collect()
    }

    fn chips(&self, cx: &Context<'_, Self>) -> Div {
        let labels = [
            ("kind-new", t!("chip.new")),
            ("kind-grew", t!("chip.grew")),
            ("kind-shrank", t!("chip.shrank")),
            ("kind-gone", t!("chip.gone")),
        ];
        h_flex()
            .flex_wrap()
            .gap(cx.design().space(Space::Small))
            .children(labels.into_iter().zip(self.kinds).enumerate().map(
                |(kind, ((id, label), is_on))| {
                    let toggle = cx.listener(move |this, _, _, cx| this.toggle(kind, cx));
                    chip(id, label, is_on, toggle, cx)
                },
            ))
    }

    /// Botão que salva o que está aberto. Só existe para o que foi lido agora.
    pub(super) fn save_button(&self, button: Button, cx: &Context<'_, Self>) -> Option<Button> {
        self.session.read(cx).current_tree()?;
        let can_save = self.shelf.read(cx).can_save();
        Some(
            button
                .icon(Icon::new(IconName::Save))
                .disabled(!can_save)
                .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
        )
    }

    /// O que aparece quando falta uma das datas.
    fn nothing(&self, cx: &Context<'_, Self>) -> Div {
        let session = self.session.read(cx);
        let space = cx.design().space(Space::Medium);
        if matches!(session.content(), Content::Live(_)) {
            let (title, detail) = (t!("waiting.title"), t!("waiting.detail"));
            return empty_state(IconName::HardDrive, title, detail, cx);
        }
        if session.taken().is_some() {
            let go = primary_button("compare-now", t!("dated.compare"), cx)
                .on_click(|_, window, cx| window.dispatch_action(Box::new(CompareWithNow), cx));
            let (title, detail) = (t!("only.title"), t!("only.detail"));
            return empty_state(IconName::FileClock, title, detail, cx).child(go);
        }
        let first = primary_button("save-first", t!("shelf.save"), cx);
        let Some(save) = self.save_button(first, cx) else {
            let go = primary_button("read-whole", t!("partial.go"), cx)
                .on_click(|_, window, cx| window.dispatch_action(Box::new(ReadNow), cx));
            let (title, detail) = (t!("partial.title"), t!("partial.detail"));
            return empty_state(IconName::FileClock, title, detail, cx).child(go);
        };
        empty_state(
            IconName::FileClock,
            t!("first.title"),
            t!("first.detail"),
            cx,
        )
        .child(
            h_flex()
                .flex_wrap()
                .justify_center()
                .gap(space)
                .child(save)
                .child(file_button(&cx.entity(), cx)),
        )
        .child(div().child(t!("first.private").into_owned()))
    }

    fn body(&self, shown: &Shown, cx: &Context<'_, Self>) -> AnyElement {
        let is_empty = shown.rows.is_empty();
        match shown.wanted.view {
            View::Treemap => self.treemap(shown, cx).into_any_element(),
            View::Files if is_empty => {
                let is_filtered = shown.wanted.kinds.contains(&false);
                let detail = if is_filtered {
                    t!("nothing.filtered")
                } else {
                    t!("nothing.files")
                };
                empty_state(IconName::File, t!("nothing.title"), detail, cx).into_any_element()
            }
            View::Folders if is_empty => {
                let (title, detail) = (t!("empty.title"), t!("empty.detail"));
                empty_state(IconName::FolderOpen, title, detail, cx).into_any_element()
            }
            View::Folders | View::Files => self.list.clone().into_any_element(),
        }
    }

    fn treemap(&self, shown: &Shown, cx: &Context<'_, Self>) -> Div {
        let design = cx.design();
        let gone = (shown.gone > 0).then(|| {
            let size = design.look.language.size(ByteSize::new(shown.gone));
            h_flex()
                .flex_wrap()
                .gap(design.space(Space::Small))
                .text_size(design.text(TextSize::Small))
                .text_color(design.colors.muted)
                .child(t!("chart.gone", size = size).into_owned())
                .child(
                    Button::new("see-gone")
                        .text()
                        .underline()
                        .label(t!("chart.see_gone"))
                        .text_size(design.text(TextSize::Small))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.kinds = KINDS.map(|kind| kind == Change::Gone);
                            this.show(View::Files, cx);
                        })),
                )
        });
        v_flex()
            .size_full()
            .px(design.space(Space::Page))
            .pb(design.space(Space::Medium))
            .gap(design.space(Space::Medium))
            .child(div().flex_1().min_h_0().w_full().child(self.charts.clone()))
            .child(
                h_flex()
                    .flex_shrink_0()
                    .flex_wrap()
                    .justify_between()
                    .gap_x(design.space(Space::Large))
                    .child(self.charts.read(cx).legend(cx))
                    .children(gone),
            )
    }

    fn failed(failure: &Failure, cx: &App) -> Div {
        let reason = match failure {
            Failure::Read(error) => read_text(error),
            Failure::OtherPlace => t!("failure.other_place").into(),
            Failure::Cancelled => SharedString::default(),
        };
        empty_state(IconName::FileX, t!("failure.title"), reason, cx)
    }

    /// Mantém o teclado em algo que está na tela. Sem foco, os atalhos param.
    fn keep_focus(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let wanted = self.focus_handle(cx);
        if wanted.contains_focused(window, cx) {
            return;
        }
        let others = [
            self.focus.clone(),
            self.list.focus_handle(cx),
            self.charts.focus_handle(cx),
        ];
        let was_here = others.iter().any(|other| other.is_focused(window))
            || self.list.focus_handle(cx).contains_focused(window, cx);
        if was_here {
            window.defer(cx, move |window, cx| window.focus(&wanted, cx));
        }
    }
}

impl Render for Comparer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        self.keep_focus(window, cx);
        let notices = [
            self.shelf.update(cx, |shelf, cx| shelf.notice(cx)),
            self.exporter.update(cx, |exporter, cx| exporter.notice(cx)),
        ];
        let design = cx.design();
        let page = v_flex()
            .size_full()
            .track_focus(&self.focus)
            .children(notices.into_iter().flatten());
        let Some(pickers) = self.pickers(cx) else {
            return page.child(div().flex_1().min_h_0().w_full().child(self.nothing(cx)));
        };
        let shown = self.shown.as_ref();
        let top = v_flex()
            .flex_shrink_0()
            .px(design.space(Space::Page))
            .pt(design.space(Space::Page))
            .gap(design.space(Space::Medium))
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .justify_between()
                    .gap(design.space(Space::Medium))
                    .child(pickers)
                    .when(self.view == View::Files, |this| this.child(self.chips(cx))),
            )
            .children(shown.map(|shown| self.summary(shown, cx)))
            .children(
                shown
                    .map(|shown| Self::doubts(shown, cx))
                    .into_iter()
                    .flatten(),
            );
        let is_chart = shown.is_some_and(|shown| shown.wanted.view == View::Treemap);
        let body = match (shown, &self.failure) {
            (Some(shown), _) => self.body(shown, cx),
            (None, Some((_, failure))) => Self::failed(failure, cx).into_any_element(),
            (None, None) => {
                let (title, detail) = (t!("working.title"), t!("working.detail"));
                empty_state(IconName::FileClock, title, detail, cx).into_any_element()
            }
        };
        page.child(top).child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .pt(design.space(Space::Medium))
                // A célula já tem a própria folga.
                .when(!is_chart, |this| {
                    this.px(design.space(Space::Page) - design.space(Space::Medium))
                })
                .child(body),
        )
    }
}

/// Botão comum de salvar, para o rodapé.
pub(super) fn plain_save(cx: &App) -> Button {
    button("save-reading", t!("shelf.save"), cx).flex_shrink_0()
}

impl From<View> for Layout {
    fn from(view: View) -> Self {
        match view {
            View::Files => Self::Files,
            View::Folders | View::Treemap => Self::Folders,
        }
    }
}
