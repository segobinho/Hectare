//! O que não pôde ser lido, com o motivo e o que fazer.

use crate::Reader;
use gpui_kit::{
    App, ClipboardItem, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window,
    assets::IconName,
    component::{Icon, h_flex, tooltip::Tooltip, v_flex},
    div,
    prelude::FluentBuilder as _,
    relative, uniform_list,
};
use hectare_design::{
    ActiveDesign as _, Part, Space, TextSize,
    components::{button, empty_state, path_text, primary_button},
};
use hectare_scan::{Issue, IssueKind, Issues, Operation, UsedEngine};
use rust_i18n::t;
use std::{borrow::Cow, fmt::Write as _, path::Path};

#[cfg(test)]
mod tests;

/// Aba "Erros".
pub struct IssuesPage {
    reader: Entity<Reader>,
    _subscription: Subscription,
}

impl IssuesPage {
    /// Cria a página.
    pub fn new(reader: Entity<Reader>, cx: &mut Context<'_, Self>) -> Self {
        let subscription = cx.observe(&reader, |_, _, cx| cx.notify());
        Self {
            reader,
            _subscription: subscription,
        }
    }

    fn footer(&self, cx: &App) -> Div {
        let design = cx.design();
        let copy = {
            let reader = self.reader.clone();
            button("copy-issues", t!("issues.copy"), cx)
                .icon(Icon::new(IconName::Copy))
                .on_click(move |_, _, cx| {
                    let text = reader
                        .read(cx)
                        .outcome()
                        .map(|outcome| list(outcome.issues.details(), outcome.engine));
                    if let Some(text) = text {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                    }
                })
        };
        let again = {
            let reader = self.reader.clone();
            primary_button("issues-try-again", t!("action.try_again"), cx)
                .on_click(move |_, _, cx| reader.update(cx, Reader::read_again))
        };
        h_flex()
            .w_full()
            .flex_shrink_0()
            .justify_end()
            .h(design.part(Part::Footer))
            .px(design.space(Space::Medium))
            .gap(design.space(Space::Medium))
            .border_t_1()
            .border_color(design.colors.divider)
            .bg(design.colors.panel)
            .child(copy)
            .child(again)
    }
}

impl Render for IssuesPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let design = cx.design();
        let muted = design.colors.muted;
        let page = v_flex().size_full().text_size(design.text(TextSize::Body));
        let Some(outcome) = self.reader.read(cx).outcome().cloned() else {
            let (title, detail) = (t!("issues.reading"), t!("issues.reading_detail"));
            return page.child(empty_state(IconName::HardDrive, title, detail, cx));
        };
        if outcome.issues.total() == 0 {
            let (title, detail) = (t!("issues.none"), t!("issues.none_detail"));
            return page.child(empty_state(IconName::Info, title, detail, cx));
        }
        let shown = outcome.issues.details().len();
        let is_cut = outcome.issues.total() > shown as u64;
        let language = design.look.language;
        let detail = if is_cut {
            t!("issues.cut", count = language.count(shown as u64))
        } else {
            t!("issues.detail")
        };
        let head = row(
            None,
            t!("issues.where").into_owned().into(),
            t!("issues.what"),
            t!("issues.todo"),
            cx,
        )
        .text_color(muted);
        let issues = outcome.issues.clone();
        page.child(
            v_flex()
                .flex_1()
                .min_h_0()
                .p(design.space(Space::Medium))
                .child(
                    div()
                        .text_size(design.text(TextSize::Title))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title(&outcome.issues, language)),
                )
                .child(
                    div()
                        .text_color(muted)
                        .pb(design.space(Space::Medium))
                        .child(detail.into_owned()),
                )
                .child(head)
                .child(
                    uniform_list("issues", shown, move |range, _, cx| {
                        range
                            .filter_map(|index| {
                                let issue = issues.details().get(index)?;
                                Some(issue_row(index, issue, outcome.engine, cx))
                            })
                            .collect()
                    })
                    .flex_1()
                    .min_h_0(),
                ),
        )
        .child(self.footer(cx))
    }
}

fn issue_row(
    index: usize,
    issue: &Issue,
    engine: UsedEngine,
    cx: &App,
) -> impl IntoElement + use<> {
    let icon = match issue.kind {
        IssueKind::Denied => IconName::Lock,
        IssueKind::Failed | IssueKind::Unrecorded => IconName::FileX,
    };
    let path = SharedString::from(issue.path.display().to_string());
    row(
        Some(icon),
        path.clone(),
        what(issue),
        what_to_do(issue, engine),
        cx,
    )
    .id(("issue", index))
    .tooltip(move |window, cx| Tooltip::new(path.clone()).build(window, cx))
}

/// Uma linha com as três colunas.
fn row(
    icon: Option<IconName>,
    path: SharedString,
    what: Cow<'static, str>,
    todo: Cow<'static, str>,
    cx: &App,
) -> Div {
    let design = cx.design();
    let muted = design.colors.muted;
    let column = || div().w(relative(0.25)).flex_shrink_0().truncate();
    h_flex()
        .w_full()
        .h(design.part(Part::Row))
        .flex_shrink_0()
        .gap(design.space(Space::Medium))
        .child(
            h_flex()
                .flex_1()
                .w_0()
                .min_w_0()
                .gap(design.space(Space::Small))
                .when_some(icon, |this, icon| {
                    this.child(
                        Icon::new(icon)
                            .size(design.part(Part::Icon))
                            .flex_shrink_0()
                            .text_color(muted),
                    )
                })
                .child(path_text(path)),
        )
        .child(column().text_color(muted).child(what.into_owned()))
        .child(column().text_color(muted).child(todo.into_owned()))
}

fn title(issues: &Issues, language: hectare_design::Language) -> String {
    let count = language.count(issues.total());
    let details = issues.details();
    let only_folders = details
        .iter()
        .all(|issue| issue.operation == Operation::ListDir)
        && details.len() as u64 == issues.total();
    match (issues.total(), only_folders) {
        (1, true) => t!("issues.one_folder"),
        (_, true) => t!("issues.folders", count = count),
        (1, false) => t!("issues.one_item"),
        (_, false) => t!("issues.items", count = count),
    }
    .into_owned()
}

fn what(issue: &Issue) -> Cow<'static, str> {
    match issue.kind {
        IssueKind::Denied => t!("issue.denied"),
        IssueKind::Failed if is_damage(issue) => match issue.operation {
            Operation::ListDir => t!("issue.damaged_folder"),
            Operation::ReadItem => t!("issue.damaged_item"),
            Operation::ReadRecord => t!("issue.damaged_record"),
        },
        IssueKind::Failed => t!("issue.failed", code = issue.code.unwrap_or(0)),
        IssueKind::Unrecorded => t!("issue.unrecorded"),
    }
}

fn what_to_do(issue: &Issue, engine: UsedEngine) -> Cow<'static, str> {
    match issue.kind {
        IssueKind::Denied if is_reserved(&issue.path) => t!("todo.reserved"),
        IssueKind::Denied if cfg!(windows) && engine == UsedEngine::Folders => t!("todo.fast"),
        IssueKind::Denied => t!("todo.permission"),
        IssueKind::Failed if is_damage(issue) => t!("todo.check_disk"),
        IssueKind::Failed => t!("todo.again"),
        IssueKind::Unrecorded => t!("todo.read_now"),
    }
}

/// Pastas que o Windows não abre nem para administradores.
fn is_reserved(path: &Path) -> bool {
    const RESERVED: [&str; 3] = ["System Volume Information", "$Recycle.Bin", "Recovery"];
    path.iter().filter_map(|name| name.to_str()).any(|name| {
        RESERVED
            .iter()
            .any(|reserved| name.eq_ignore_ascii_case(reserved))
    })
}

/// Falhas que vêm do próprio disco.
fn is_damage(issue: &Issue) -> bool {
    // CRC, arquivo danificado e estrutura do disco danificada.
    const WINDOWS: [i32; 3] = [23, 1392, 1393];
    // Falha de entrada e saída.
    const UNIX: [i32; 1] = [5];
    let codes: &[i32] = if cfg!(windows) { &WINDOWS } else { &UNIX };
    issue.operation == Operation::ReadRecord || issue.code.is_some_and(|code| codes.contains(&code))
}

/// Uma linha por problema, para colar em outro lugar.
fn list(issues: &[Issue], engine: UsedEngine) -> String {
    let mut text = String::new();
    for issue in issues {
        // Escrever em uma `String` não falha.
        let _ = writeln!(
            text,
            "{}\t{}\t{}",
            issue.path.display(),
            what(issue),
            what_to_do(issue, engine)
        );
    }
    text
}
