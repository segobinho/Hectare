//! Telas de tipos e de idade. As duas saem da mesma conta.

use crate::{filters::Condition, work::Work};
use gpui_kit::{
    App, Context, Div, ElementId, EventEmitter, FocusHandle, Focusable, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
    assets::IconName,
    component::{
        button::{Button, ButtonVariants as _},
        h_flex, v_flex,
    },
    div,
    prelude::FluentBuilder as _,
    relative,
};
use hectare_analyze::{AgeFilter, Share, Summary, summarize};
use hectare_core::{Age, ByteSize, FileKind, Timestamp, Tree};
use hectare_design::{
    ActiveDesign as _, Corner, Part, Space, TextSize,
    components::{empty_state, meter, sample},
};
use rust_i18n::t;
use std::sync::Arc;

/// Qual das duas divisões está à vista.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum View {
    Kinds,
    Ages,
}

/// A pessoa quer ver na busca os arquivos com esta condição.
#[derive(Clone, Debug)]
pub(crate) struct SeeFiles(pub Condition);

/// Quanto cada tipo e cada idade ocupam.
pub(crate) struct SummaryPage {
    view: View,
    tree: Option<Arc<Tree>>,
    summary: Option<Summary>,
    working: Option<Work>,
    focus: FocusHandle,
}

impl EventEmitter<SeeFiles> for SummaryPage {}

/// Larguras em algarismos.
const NAME: u16 = 30;
const SIZE: u16 = 12;
const SHARE: u16 = 7;
const LINK: u16 = 14;

impl SummaryPage {
    pub(crate) fn new(cx: &mut Context<'_, Self>) -> Self {
        Self {
            view: View::Kinds,
            tree: None,
            summary: None,
            working: None,
            focus: cx.focus_handle(),
        }
    }

    /// Muda a divisão e calcula de novo se `tree` for nova.
    pub(crate) fn refresh(&mut self, view: View, tree: Arc<Tree>, cx: &mut Context<'_, Self>) {
        self.view = view;
        cx.notify();
        let is_same = |old: &Arc<Tree>| Arc::ptr_eq(old, &tree);
        if self.tree.as_ref().is_some_and(is_same) {
            return;
        }
        self.tree = Some(tree.clone());
        let now = Timestamp::now();
        let work = move |cancel: &_| summarize(&tree, now, cancel);
        let done = |this: &mut Self, summary, cx: &mut Context<'_, Self>| {
            this.working = None;
            this.summary = Some(summary);
            cx.notify();
        };
        self.working = Some(Work::start(work, done, cx));
    }

    /// Solta a árvore e os números.
    pub(crate) fn clear(&mut self, _: &mut Context<'_, Self>) {
        self.tree = None;
        self.summary = None;
        self.working = None;
    }

    /// Solta uma árvore que já foi trocada por outra. Os números ficam até os
    /// novos chegarem.
    pub(crate) fn release(&mut self, current: &Arc<Tree>) {
        if self
            .tree
            .take_if(|old| !Arc::ptr_eq(old, current))
            .is_some()
        {
            self.working = None;
        }
    }

    fn kinds(&self, summary: &Summary, cx: &mut Context<'_, Self>) -> Div {
        let design = cx.design();
        let mut kinds: Vec<_> = FileKind::ALL
            .into_iter()
            .map(|kind| (kind, summary.kind(kind)))
            .filter(|(_, share)| share.files > 0)
            .collect();
        kinds.sort_by_key(|(_, share)| std::cmp::Reverse(share.disk));
        let total = summary.total().disk;
        let largest = kinds
            .first()
            .map_or(ByteSize::ZERO, |(_, share)| share.disk);
        let muted = |text| div().text_color(design.colors.muted).child(text);
        let title = h_flex()
            .w_full()
            .h(design.part(Part::Row))
            .px(design.space(Space::Medium))
            .gap(design.space(Space::Medium))
            .child(muted(t!("column.kind").into_owned()).flex_1())
            .child(number(t!("column.size"), SIZE, cx).text_color(design.colors.muted))
            .child(number(t!("column.share"), SHARE, cx).text_color(design.colors.muted))
            .child(div().w(design.digits(LINK)));
        let stack = stack(&kinds, total, cx);
        let rows: Vec<_> = kinds
            .into_iter()
            .map(|(kind, share)| self.kind_row(kind, share, largest, total, cx))
            .collect();
        v_flex()
            .w_full()
            .gap(cx.design().space(Space::Large))
            .child(stack)
            .child(v_flex().w_full().child(title).children(rows))
    }

    fn kind_row(
        &self,
        kind: FileKind,
        share: Share,
        largest: ByteSize,
        total: ByteSize,
        cx: &mut Context<'_, Self>,
    ) -> Div {
        let design = cx.design();
        let (language, colors) = (design.look.language, design.colors);
        let name = language.kind(kind);
        let bar = meter(
            fraction(share.disk, largest),
            colors.divider,
            colors.fill,
            cx,
        );
        h_flex()
            .w_full()
            .h(design.part(Part::Row))
            .px(design.space(Space::Medium))
            .gap(design.space(Space::Medium))
            .child(
                h_flex()
                    .w(design.digits(NAME))
                    .flex_shrink(1.)
                    .gap(design.space(Space::Small))
                    .child(sample(colors.chart.kinds[kind as usize].fill, None, cx))
                    .child(name),
            )
            .child(div().flex_1().child(bar))
            .child(number(language.size(share.disk), SIZE, cx))
            .child(number(language.percent(share.disk, total), SHARE, cx))
            .child(h_flex().w(design.digits(LINK)).justify_end().child(link(
                ("see-kind", kind as usize),
                name,
                Condition::Kind(kind),
                cx,
            )))
    }

    fn ages(&self, summary: &Summary, cx: &mut Context<'_, Self>) -> Div {
        let design = cx.design();
        let language = design.look.language;
        let shares = Age::ALL.map(|age| (age, summary.age(age)));
        let largest = shares.iter().map(|(_, share)| share.disk).max();
        let largest = largest.unwrap_or(ByteSize::ZERO);
        let old = language.size(summary.age(Age::Older).disk);
        let title = v_flex()
            .flex_shrink_0()
            .gap(design.space(Space::Hair))
            .child(
                div()
                    .text_size(design.text(TextSize::Title))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("age.title", size = old).into_owned()),
            )
            .child(
                div()
                    .text_color(design.colors.muted)
                    .child(t!("age.detail").into_owned()),
            );
        let undated = summary.undated;
        let undated = (undated.files > 0).then(|| {
            let size = language.size(undated.disk);
            let text = match undated.files {
                1 => t!("age.undated.one", size = size),
                count => t!(
                    "age.undated.many",
                    count = language.count(count),
                    size = size
                ),
            };
            div()
                .flex_shrink_0()
                .text_color(design.colors.muted)
                .child(text.into_owned())
        });
        let gap = design.space(Space::Medium);
        let height = design.part(Part::Columns);
        let columns = shares.map(|(age, share)| self.age_column(age, share, largest, cx));
        v_flex()
            .size_full()
            .gap(cx.design().space(Space::Page))
            .child(title)
            .child(
                h_flex()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .max_h(height)
                    .items_stretch()
                    .gap(gap)
                    .children(columns),
            )
            .children(undated)
    }

    fn age_column(
        &self,
        age: Age,
        share: Share,
        largest: ByteSize,
        cx: &mut Context<'_, Self>,
    ) -> Div {
        let design = cx.design();
        let colors = design.colors;
        let name = design.look.language.age(age);
        let height = fraction(share.disk, largest);
        // Só o que não muda há mais tempo ganha destaque: é o assunto da tela.
        let fill = if age == Age::Older {
            colors.accent
        } else {
            colors.fill
        };
        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(div().flex_basis(Pixels::ZERO).flex_grow(1. - height))
            .child(
                div()
                    .flex_shrink_0()
                    .pb(design.space(Space::Small))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(design.look.language.size(share.disk)),
            )
            .child(
                div()
                    .w_full()
                    .flex_basis(Pixels::ZERO)
                    .flex_grow(height)
                    .min_h(design.space(Space::Hair))
                    .rounded_t(design.corner(Corner::Small))
                    .bg(fill),
            )
            .child(
                v_flex()
                    .flex_shrink_0()
                    .items_start()
                    .pt(design.space(Space::Small))
                    .child(name)
                    .when(share.files > 0, |this| {
                        let condition = Condition::Age(AgeFilter::Within(age));
                        this.child(link(("see-age", age as usize), name, condition, cx))
                    }),
            )
    }
}

/// Barra com todos os tipos lado a lado.
fn stack(kinds: &[(FileKind, Share)], total: ByteSize, cx: &App) -> Div {
    let design = cx.design();
    let shown = kinds
        .iter()
        .filter(|(_, share)| share.disk > ByteSize::ZERO);
    let corner = design.corner(Corner::Small);
    let last = shown.clone().count().saturating_sub(1);
    h_flex()
        .w_full()
        .h(design.part(Part::Stack))
        .gap(design.space(Space::Hair))
        .children(shown.enumerate().map(|(index, (kind, share))| {
            div()
                .when(index == 0, |this| this.rounded_l(corner))
                .when(index == last, |this| this.rounded_r(corner))
                .h_full()
                // Um tipo muito pequeno ainda aparece.
                .min_w(design.part(Part::Mark))
                .flex_basis(relative(fraction(share.disk, total)))
                .flex_shrink(1.)
                .bg(design.colors.chart.kinds[*kind as usize].fill)
        }))
}

fn number(text: impl Into<SharedString>, digits: u16, cx: &App) -> Div {
    h_flex()
        .flex_shrink_0()
        .w(cx.design().digits(digits))
        .justify_end()
        .child(text.into())
}

/// “Ver arquivos”, que abre a busca com uma condição só.
fn link(
    id: impl Into<ElementId>,
    name: &'static str,
    condition: Condition,
    cx: &mut Context<'_, SummaryPage>,
) -> Button {
    let muted = cx.design().colors.muted;
    Button::new(id)
        .text()
        .text_color(muted)
        .font_weight(FontWeight::NORMAL)
        .accessibility_label(t!("files.see_of", name = name))
        .child(div().underline().child(t!("files.see").into_owned()))
        .on_click(cx.listener(move |_, _, _, cx| cx.emit(SeeFiles(condition.clone()))))
}

fn fraction(part: ByteSize, total: ByteSize) -> f32 {
    // A diferença por arredondamento é menor que um pixel.
    (part.bytes() as f64 / total.bytes().max(1) as f64) as f32
}

impl Focusable for SummaryPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SummaryPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let content = self.summary.map(|summary| {
            if summary.total().files == 0 {
                let (title, detail) = (t!("empty.title"), t!("empty.detail"));
                return empty_state(IconName::FolderOpen, title, detail, cx);
            }
            match self.view {
                View::Kinds => self.kinds(&summary, cx),
                View::Ages => self.ages(&summary, cx),
            }
        });
        let design = cx.design();
        div()
            .id("summary")
            .track_focus(&self.focus)
            .size_full()
            .p(design.space(Space::Page))
            .overflow_y_scroll()
            .text_size(design.text(TextSize::Body))
            .children(content)
    }
}
