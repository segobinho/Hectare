//! A pergunta antes de apagar.

use crate::{Cleaner, check::Checked, report::reason_text, table::name_of};
use gpui_kit::{
    App, Div, Entity, FontWeight, ParentElement as _, SharedString, Styled as _, Window,
    assets::IconName,
    component::{
        Disableable as _, Icon, WindowExt as _, checkbox::Checkbox, dialog::Dialog, h_flex, v_flex,
    },
    div,
    prelude::FluentBuilder as _,
};
use hectare_design::{
    ActiveDesign as _, Corner, Part, Space, TextSize,
    components::{Tone, button, danger_button, notice_block},
};
use hectare_ops::{Method, Planned};
use rust_i18n::t;

/// Quantos nomes um aviso mostra.
const NAMES: usize = 3;

struct Warning {
    icon: IconName,
    title: SharedString,
    detail: SharedString,
}

/// Os textos da pergunta. Ficam prontos, porque a janela ainda é desenhada
/// enquanto fecha.
struct Question {
    method: Method,
    title: SharedString,
    detail: SharedString,
    warnings: Vec<Warning>,
}

impl Question {
    fn new(checked: &Checked, method: Method, cx: &App) -> Self {
        let language = cx.design().look.language;
        let items = checked.plan.items();
        let count = language.count(items.len() as u64);
        let size = language.size(checked.size);
        let title = match (method, items.len()) {
            (Method::Trash, 1) => t!("confirm.trash.one"),
            (Method::Trash, _) => t!("confirm.trash.many", count = count),
            (Method::Delete, 1) => t!("confirm.delete.one"),
            (Method::Delete, _) => t!("confirm.delete.many", count = count),
        };
        let detail = match method {
            Method::Trash => t!("confirm.trash.detail", size = size),
            Method::Delete => t!("confirm.size", size = size),
        };
        Self {
            method,
            title: title.into(),
            detail: detail.into(),
            warnings: warnings(checked, cx),
        }
    }
}

fn warnings(checked: &Checked, cx: &App) -> Vec<Warning> {
    let language = cx.design().look.language;
    let number = |count: usize| language.count(count as u64);
    let (items, refused) = (checked.plan.items(), checked.plan.refused());
    let mut warnings = Vec::new();

    let changed: Vec<_> = items
        .iter()
        .filter_map(|item| Some((item, item.files_before()?)))
        .collect();
    if !changed.is_empty() {
        let lines = changed.iter().map(|(item, before)| {
            let (now, before) = (language.count(item.files()), language.count(*before));
            let name = name_of(item.item());
            t!(
                "warning.changed.line",
                name = name,
                now = now,
                before = before
            )
            .into_owned()
        });
        warnings.push(Warning {
            icon: IconName::TriangleAlert,
            title: match changed.len() {
                1 => t!("warning.changed.one").into(),
                count => t!("warning.changed.many", count = number(count)).into(),
            },
            detail: some(lines),
        });
    }
    let count = |wanted: fn(&Planned) -> bool| items.iter().filter(|item| wanted(item)).count();
    match count(Planned::is_cloud) {
        0 => {}
        1 => warnings.push(Warning {
            icon: IconName::Cloud,
            title: t!("warning.cloud.one").into(),
            detail: t!("warning.cloud.one_detail").into(),
        }),
        many => warnings.push(Warning {
            icon: IconName::Cloud,
            title: t!("warning.cloud.many", count = number(many)).into(),
            detail: t!("warning.cloud.many_detail").into(),
        }),
    }
    match count(Planned::has_other_names) {
        0 => {}
        1 => warnings.push(Warning {
            icon: IconName::Info,
            title: t!("warning.names.one").into(),
            detail: t!("warning.names.detail").into(),
        }),
        many => warnings.push(Warning {
            icon: IconName::Info,
            title: t!("warning.names.many", count = number(many)).into(),
            detail: t!("warning.names.detail").into(),
        }),
    }
    if !refused.is_empty() {
        let lines = refused
            .iter()
            .map(|(item, reason)| format!("{}: {}.", name_of(item), reason_text(*reason)));
        warnings.push(Warning {
            icon: IconName::Shield,
            title: match refused.len() {
                1 => t!("warning.refused.one").into(),
                count => t!("warning.refused.many", count = number(count)).into(),
            },
            detail: some(lines),
        });
    }
    warnings
}

/// As primeiras frases, uma por linha.
fn some(lines: impl ExactSizeIterator<Item = String>) -> SharedString {
    let is_cut = lines.len() > NAMES;
    let mut text = lines.take(NAMES).collect::<Vec<_>>().join("\n");
    if is_cut {
        text.push_str("\n…");
    }
    text.into()
}

/// Abre a pergunta. Fechar de qualquer jeito, menos pelo botão que apaga, volta
/// para a lista.
pub(crate) fn ask(
    cleaner: &Entity<Cleaner>,
    checked: &Checked,
    method: Method,
    window: &mut Window,
    cx: &mut App,
) {
    let question = Question::new(checked, method, cx);
    let cleaner = cleaner.clone();
    window.open_dialog(cx, move |dialog, _, cx| {
        let design = cx.design();
        let closed = cleaner.clone();
        surface(dialog, cx)
            .title(question.title.clone())
            .on_close(move |_, _, cx| closed.update(cx, Cleaner::give_up))
            .child(body(&question, &cleaner, cx))
            .footer(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap(design.space(Space::Medium))
                    .child(cancel(&cleaner, cx))
                    .child(go(&question, &cleaner, cx)),
            )
    });
}

fn surface(dialog: Dialog, cx: &App) -> Dialog {
    let design = cx.design();
    dialog
        .centered()
        .close_button(false)
        .width(design.part(Part::Dialog))
        .p(design.space(Space::Page))
        .rounded(design.corner(Corner::Large))
        .bg(design.colors.background)
        .border_color(design.colors.border)
        .text_size(design.text(TextSize::Page))
}

fn body(question: &Question, cleaner: &Entity<Cleaner>, cx: &App) -> Div {
    let design = cx.design();
    let is_final = question.method == Method::Delete;
    v_flex()
        .w_full()
        .gap(design.space(Space::Medium))
        .child(
            h_flex()
                .flex_wrap()
                .gap_x(design.space(Space::Small) / 2.)
                .child(div().min_w_0().child(question.detail.clone()))
                .when(is_final, |this| {
                    this.child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child(t!("confirm.no_return").into_owned()),
                    )
                }),
        )
        .children(question.warnings.iter().map(|warning| {
            let (title, detail) = (warning.title.clone(), warning.detail.clone());
            notice_block(Tone::Warning, warning.icon, title, detail, cx)
        }))
        .when(is_final, |this| {
            let cleaner = cleaner.clone();
            this.child(
                Checkbox::new("understood")
                    .label(SharedString::from(t!("confirm.understood")))
                    .checked(cleaner.read(cx).is_understood())
                    .text_size(design.text(TextSize::Page))
                    .on_change(move |&understood, window, cx| {
                        cleaner.update(cx, |cleaner, cx| cleaner.understand(understood, cx));
                        // A pergunta fica em uma camada que não observa a tela.
                        window.refresh();
                    }),
            )
        })
}

fn cancel(cleaner: &Entity<Cleaner>, cx: &App) -> impl gpui_kit::IntoElement + use<> {
    let cleaner = cleaner.clone();
    button("cancel-cleanup", t!("confirm.cancel"), cx).on_click(move |_, window, cx| {
        cleaner.update(cx, Cleaner::give_up);
        window.close_dialog(cx);
    })
}

fn go(
    question: &Question,
    cleaner: &Entity<Cleaner>,
    cx: &App,
) -> impl gpui_kit::IntoElement + use<> {
    let cleaner = cleaner.clone();
    let (label, is_ready) = match question.method {
        Method::Trash => (t!("list.trash"), true),
        Method::Delete => (t!("confirm.delete.go"), cleaner.read(cx).is_understood()),
    };
    danger_button("confirm-cleanup", label, cx)
        .icon(Icon::new(IconName::Trash))
        .disabled(!is_ready)
        .on_click(move |_, window, cx| {
            cleaner.update(cx, Cleaner::confirm);
            window.close_dialog(cx);
        })
}
