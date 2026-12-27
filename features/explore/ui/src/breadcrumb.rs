//! Caminho clicável na barra do topo.

use gpui_kit::{
    App, Div, Entity, FontWeight, InteractiveElement as _, ParentElement as _, SharedString,
    Stateful, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
    },
    div,
    prelude::FluentBuilder as _,
};
use hectare_core::ItemPath;
use hectare_design::{ActiveDesign as _, Language, Space, TextSize};
use hectare_session::Session;
use rust_i18n::t;
use std::rc::Rc;

#[cfg(test)]
mod tests;

/// Pastas do fim do caminho que sempre aparecem. As do meio viram "…".
const SHOWN: usize = 2;

/// Um passo do caminho.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Step {
    label: SharedString,
    folder: ItemPath,
}

/// Desenha "Este PC / Disco C: / Pasta". `go_home` é chamada em "Este PC".
pub fn breadcrumb(
    session: &Entity<Session>,
    go_home: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let design = cx.design();
    let colors = design.colors;
    let go_home = Rc::new(go_home);
    let steps = steps(session.read(cx), design.look.language);
    let last = steps.len().saturating_sub(1);
    let link = |id: SharedString, label: SharedString| {
        Button::new(id)
            .text()
            .label(label)
            .text_color(colors.bar_muted)
            .font_weight(FontWeight::NORMAL)
            .min_w_0()
    };
    h_flex()
        .id("breadcrumb")
        .min_w_0()
        .flex_shrink_1()
        .overflow_hidden()
        .gap(design.space(Space::Small))
        .text_size(design.text(TextSize::Body))
        .text_color(colors.bar_muted)
        .child(
            link("home".into(), t!("path.computer").into())
                .flex_shrink_0()
                .on_click(move |_, window, cx| go_home(window, cx)),
        )
        .children(steps.into_iter().enumerate().map(|(index, step)| {
            h_flex()
                .min_w_0()
                .gap(design.space(Space::Small))
                .child(div().flex_shrink_0().child("/"))
                .map(|this| {
                    if index == last {
                        // A pasta atual não leva a lugar nenhum.
                        return this.child(
                            div()
                                .id("current-folder")
                                .test_support()
                                .aria_label(step.label.clone())
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(colors.bar_text)
                                .child(step.label),
                        );
                    }
                    let session = session.clone();
                    let is_gap = step.label.as_ref() == GAP;
                    this.child(
                        link(SharedString::from(format!("step-{index}")), step.label)
                            .when(is_gap, |this| this.accessibility_label(t!("path.hidden")))
                            .on_click(move |_, _, cx| {
                                session.update(cx, |session, cx| {
                                    session.enter(step.folder.clone(), cx);
                                });
                            }),
                    )
                })
        }))
}

const GAP: &str = "…";

/// O lugar aberto, as pastas do fim e, entre eles, "…" se houver outras. O "…"
/// leva à mais próxima das escondidas.
fn steps(session: &Session, language: Language) -> Vec<Step> {
    let Some(place) = session.place() else {
        return Vec::new();
    };
    let mut steps = Vec::new();
    let mut folder = session.folder().clone();
    while let Some(parent) = folder.parent() {
        let label = if steps.len() < SHOWN {
            String::from_utf8_lossy(folder.name()).into_owned().into()
        } else {
            GAP.into()
        };
        let is_gap = steps.len() == SHOWN;
        steps.push(Step { label, folder });
        if is_gap {
            break;
        }
        folder = parent;
    }
    let label = match session.taken() {
        None => place.name.clone(),
        Some(taken) => {
            let date = language.long_date(taken);
            t!("path.dated", name = place.name, date = date).into()
        }
    };
    steps.push(Step {
        label,
        folder: ItemPath::root(),
    });
    steps.reverse();
    steps
}
