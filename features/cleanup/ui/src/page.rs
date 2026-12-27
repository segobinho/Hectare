//! Desenho da tela, em cada ponto da limpeza.

use crate::{
    Cleaner, CleanerEvent,
    cleaner::{Cleaning, Run, Stage},
    report::Report,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Focusable as _, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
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
    ActiveDesign as _, Space, TextSize,
    components::{
        Tone, button, danger_button, empty_state, footer, footer_text, meter, notice_band,
        notice_block, path_text, primary_button,
    },
};
use hectare_ops::{Method, open_trash};
use rust_i18n::t;

impl Render for Cleaner {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let shows_list = self.shows_list(cx);
        if std::mem::replace(&mut self.showed_list, shows_list) != shows_list {
            // O que tinha o foco saiu da tela.
            let focus = self.focus_handle(cx);
            window.defer(cx, move |window, cx| window.focus(&focus, cx));
        }
        let page = match &self.stage {
            Stage::List if !shows_list => empty(cx),
            // A lista continua atrás da pergunta.
            Stage::List | Stage::Checking(_) | Stage::Asking { .. } => self.list_page(cx),
            Stage::Cleaning(run, cleaning) => running(run, cleaning, cx).into_any_element(),
            Stage::Done(report) => self.done(report, cx).into_any_element(),
        };
        div()
            .size_full()
            // A mesma cor da tabela, para a tela ser uma peça só.
            .bg(cx.design().colors.panel)
            .track_focus(&self.focus)
            .child(page)
    }
}

fn empty(cx: &mut Context<'_, Cleaner>) -> AnyElement {
    let explore = explore_button(cx);
    v_flex()
        .size_full()
        .child(div().flex_1().min_h_0().w_full().child(empty_state(
            IconName::Trash,
            t!("empty.title"),
            t!("empty.detail"),
            cx,
        )))
        .child(footer(cx).justify_end().child(explore))
        .into_any_element()
}

fn explore_button(cx: &mut Context<'_, Cleaner>) -> Button {
    primary_button("explore", t!("done.explore"), cx)
        .on_click(cx.listener(|_, _, _, cx| cx.emit(CleanerEvent::Explore)))
}

fn title(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_size(cx.design().text(TextSize::Title))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

fn muted(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_color(cx.design().colors.muted)
        .child(text.into())
}

impl Cleaner {
    /// O aviso sobre o que não entrou na lista, para a janela mostrar acima de
    /// qualquer tela.
    pub fn notice(&self, cx: &mut Context<'_, Self>) -> Option<Div> {
        let refused = self.refused.clone()?;
        let close = button("close-refused", t!("refused.close"), cx)
            .ghost()
            .on_click(cx.listener(|this, _, _, cx| this.close_notice(cx)));
        Some(notice_band(
            Tone::Warning,
            IconName::Shield,
            refused.title,
            refused.detail,
            close,
            cx,
        ))
    }

    fn list_page(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let design = cx.design();
        let language = design.look.language;
        let (size, count) = self.chosen;
        let size = language.size(size);
        let heading = match count {
            0 => t!("list.none"),
            1 => t!("list.one", size = size),
            _ => t!(
                "list.many",
                size = size,
                count = language.count(count as u64)
            ),
        };
        let heading = v_flex()
            .flex_shrink_0()
            .px(design.space(Space::Medium))
            .pt(design.space(Space::Large))
            .pb(design.space(Space::Small))
            .gap(design.space(Space::Hair))
            .child(title(heading, cx))
            .child(muted(t!("list.detail"), cx));
        v_flex()
            .size_full()
            .child(heading)
            .child(div().flex_1().min_h_0().w_full().child(self.list.clone()))
            .child(self.list_footer(cx))
            .into_any_element()
    }

    fn list_footer(&self, cx: &mut Context<'_, Self>) -> Div {
        if matches!(self.stage, Stage::Checking(_)) {
            let stop = stop_button(cx).on_click(cx.listener(|this, _, _, cx| this.stop(cx)));
            return footer(cx)
                .child(footer_text(None, t!("list.checking"), cx))
                .child(stop);
        }
        let can_start = matches!(self.stage, Stage::List)
            && self.chosen.1 > 0
            && self.session.read(cx).can_clean();
        let hint = if !self.session.read(cx).can_clean() {
            t!("list.partial")
        } else if self.has_trash == Some(false) {
            t!("list.no_trash")
        } else {
            t!("list.trash_hint")
        };
        let delete = button("delete", t!("list.delete"), cx)
            .ghost()
            .disabled(!can_start)
            .on_click(cx.listener(|this, _, window, cx| this.start(Method::Delete, window, cx)));
        let trash = danger_button("trash", t!("list.trash"), cx)
            .icon(Icon::new(IconName::Trash))
            .disabled(!can_start || self.has_trash != Some(true))
            .on_click(cx.listener(|this, _, window, cx| this.start(Method::Trash, window, cx)));
        footer(cx)
            .child(footer_text(None, hint, cx))
            .child(delete)
            .child(trash)
    }

    fn done(&self, report: &Report, cx: &mut Context<'_, Self>) -> Div {
        let explore = explore_button(cx);
        let back = button("back-to-list", t!("done.list"), cx)
            .on_click(cx.listener(|this, _, _, cx| this.show_list(cx)));
        let design = cx.design();
        let language = design.look.language;
        let has_gone = report.gone + report.partial > 0;
        let block = has_gone.then(|| gained(report, cx));
        let missing = match report.missing {
            0 => None,
            1 => Some(t!("done.missing.one")),
            count => Some(t!(
                "done.missing.many",
                count = language.count(count as u64)
            )),
        };
        let left = match report.left {
            0 => None,
            1 if report.partial > 0 => Some((t!("done.left.one"), t!("done.partial.one"))),
            1 => Some((t!("done.left.one"), t!("done.left.one_detail"))),
            count => {
                let detail = match report.partial {
                    0 => t!("done.left.many_detail"),
                    1 => t!("done.partial.some_one"),
                    _ => t!("done.partial.some_many"),
                };
                let count = language.count(count as u64);
                Some((t!("done.left.many", count = count), detail))
            }
        };
        let has_left = left.is_some();
        let hint = (has_gone || report.missing > 0).then(|| t!("done.updated"));
        let gap = design.space(Space::Medium);
        let top = v_flex()
            .flex_shrink_0()
            .px(design.space(Space::Page))
            .pt(design.space(Space::Page))
            .gap(gap)
            .child(title(done_title(report, cx), cx))
            .children(block)
            .children(missing.map(|text| muted(text, cx)))
            .children(left.map(|(title, detail)| {
                v_flex()
                    .pt(design.space(Space::Small))
                    .gap(design.space(Space::Hair))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title.into_owned()),
                    )
                    .child(muted(detail, cx))
            }));
        v_flex()
            .size_full()
            .child(top)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    // A célula já tem a própria folga.
                    .px(design.space(Space::Page) - design.space(Space::Medium))
                    .pt(gap)
                    .when(has_left, |this| this.child(self.left.clone())),
            )
            .child(
                footer(cx)
                    .child(footer_text(None, hint.unwrap_or_default(), cx))
                    .when(has_left, |this| this.child(back))
                    .child(explore),
            )
    }
}

fn done_title(report: &Report, cx: &App) -> SharedString {
    let count = cx.design().look.language.count(report.gone as u64);
    match (report.method, report.gone) {
        (_, 0) if report.partial > 0 => t!("done.partial.title").into(),
        (_, 0) => t!("done.none").into(),
        (Method::Trash, 1) => t!("done.trash.one").into(),
        (Method::Trash, _) => t!("done.trash.many", count = count).into(),
        (Method::Delete, 1) => t!("done.delete.one").into(),
        (Method::Delete, _) => t!("done.delete.many", count = count).into(),
    }
}

/// Quanto espaço a limpeza deu, ou vai dar depois de esvaziar a Lixeira.
fn gained(report: &Report, cx: &App) -> Div {
    let design = cx.design();
    let size = design.look.language.size(report.freed);
    let (title, detail) = match report.method {
        Method::Trash => (t!("done.ready", size = size), t!("done.ready_detail")),
        Method::Delete => (t!("done.freed", size = size), t!("done.freed_detail")),
    };
    let block = notice_block(Tone::Success, IconName::CircleCheck, title, detail, cx);
    block.when(report.method == Method::Trash, |this| {
        this.items_center()
            .child(
                button("open-trash", t!("done.open_trash"), cx).on_click(|_, _, cx| {
                    // Abrir outro programa pode demorar.
                    cx.background_spawn(async { open_trash() }).detach();
                }),
            )
    })
}

fn stop_button(cx: &App) -> Button {
    button("stop-cleanup", t!("running.stop"), cx)
        .flex_shrink_0()
        .icon(Icon::new(IconName::CircleX))
}

fn running(run: &Run, cleaning: &Cleaning, cx: &mut Context<'_, Cleaner>) -> Div {
    let stop = stop_button(cx)
        .disabled(run.progress.is_stopped())
        .on_click(cx.listener(|this, _, _, cx| this.stop(cx)));
    let design = cx.design();
    let colors = design.colors;
    let language = design.look.language;
    let progress = &run.progress;
    let heading = {
        let count = language.count(cleaning.paths.len() as u64);
        match (cleaning.method, cleaning.paths.len()) {
            (Method::Trash, 1) => t!("running.trash.one"),
            (Method::Trash, _) => t!("running.trash.many", count = count),
            (Method::Delete, 1) => t!("running.delete.one"),
            (Method::Delete, _) => t!("running.delete.many", count = count),
        }
    };
    let current = cleaning.paths.get(progress.current());
    let files = progress.files().min(cleaning.files);
    let amount = t!(
        "running.files",
        done = language.count(files),
        total = language.count(cleaning.files)
    );
    let (detail, so_far) = match cleaning.method {
        Method::Trash => (t!("running.trash.detail"), t!("running.trash.moved")),
        Method::Delete => {
            let size = language.size(ByteSize::new(progress.bytes()));
            (
                t!("running.delete.detail"),
                t!("running.delete.freed", size = size),
            )
        }
    };
    let so_far = if progress.is_stopped() {
        t!("running.stopping")
    } else {
        so_far
    };
    let fraction = files as f64 / cleaning.files.max(1) as f64;
    let content = v_flex()
        .flex_1()
        .min_h_0()
        .p(design.space(Space::Page))
        .gap(design.space(Space::Medium))
        .child(title(heading, cx))
        .child(
            h_flex()
                .gap(design.space(Space::Medium))
                .child(
                    path_text(current.cloned().unwrap_or_default())
                        .flex_1()
                        .text_color(colors.muted),
                )
                .child(div().flex_shrink_0().child(amount.into_owned())),
        )
        .child(meter(fraction as f32, colors.divider, colors.fill, cx))
        .child(muted(detail, cx));
    v_flex()
        .size_full()
        .child(content)
        .child(footer(cx).child(footer_text(None, so_far, cx)).child(stop))
}
