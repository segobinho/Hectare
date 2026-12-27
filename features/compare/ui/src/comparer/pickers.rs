//! A escolha das duas datas.

use super::Comparer;
use crate::actions::CompareWithNow;
use gpui_kit::{
    Context, Entity, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _,
    WeakEntity,
    assets::IconName,
    component::{
        Icon,
        button::Button,
        h_flex,
        menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
    },
    div,
};
use hectare_design::{
    ActiveDesign as _, Corner, Language, Part, Space, TextSize, components::button,
};
use hectare_session::ShowReadings;
use hectare_snapshot::Saved;
use rust_i18n::t;
use std::path::PathBuf;

/// Largura de um campo de data, em algarismos.
const FIELD: u16 = 18;
/// Espaço entre a data e o tamanho no menu, em algarismos.
const GAP: u16 = 6;

/// Qual dos dois campos.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Before,
    After,
}

/// O que um campo oferece.
#[derive(Clone)]
struct Choices {
    end: End,
    comparer: WeakEntity<Comparer>,
    readings: Vec<Saved>,
    /// O que está escolhido. `None` é agora.
    chosen: Option<PathBuf>,
    /// O que está no outro campo não pode ser escolhido neste.
    other: Option<PathBuf>,
    language: Language,
}

impl Comparer {
    /// Os dois campos, com a seta entre eles.
    pub(super) fn pickers(&self, cx: &Context<'_, Self>) -> Option<gpui_kit::Div> {
        let readings = self.readings(cx);
        let (before, after) = self.sides(&readings, cx)?;
        let design = cx.design();
        let choices = |end, chosen: Option<PathBuf>, other| Choices {
            end,
            comparer: cx.weak_entity(),
            readings: readings.clone(),
            chosen,
            other,
            language: design.look.language,
        };
        let old = choices(End::Before, Some(before.clone()), after.clone());
        let new = choices(End::After, after, Some(before));
        Some(
            h_flex()
                .flex_shrink_0()
                .gap(design.space(Space::Medium))
                .child(self.picker(old, cx))
                .child(
                    Icon::new(IconName::ArrowRight)
                        .size(design.part(Part::Icon))
                        .text_color(design.colors.muted),
                )
                .child(self.picker(new, cx)),
        )
    }

    fn picker(&self, choices: Choices, cx: &Context<'_, Self>) -> impl IntoElement + use<> {
        let design = cx.design();
        let language = design.look.language;
        let taken = choices.chosen.as_ref().and_then(|path| {
            let saved = choices.readings.iter().find(|saved| saved.path == *path)?;
            Some(saved.info.details.taken)
        });
        let (label, full): (SharedString, SharedString) = match taken {
            Some(taken) => (
                language.long_date(taken).into(),
                language.date_and_time(taken).into(),
            ),
            None => (t!("side.now").into(), t!("side.now").into()),
        };
        let (id, name) = match choices.end {
            End::Before => ("side-before", t!("side.before", date = full)),
            End::After => ("side-after", t!("side.after", date = full)),
        };
        // O botão pronto centraliza o texto, e um campo começa à esquerda.
        Button::new(id)
            .h(design.part(Part::Control))
            .px(design.space(Space::Medium))
            .rounded(design.corner(Corner::Control))
            .text_size(design.text(TextSize::Body))
            .w(design.digits(FIELD))
            .font_weight(FontWeight::NORMAL)
            .accessibility_label(name)
            .child(div().w_full().child(label))
            .dropdown_menu(move |menu, _, _| choices.menu(menu))
    }

    fn choose(&mut self, end: End, path: Option<PathBuf>, cx: &mut Context<'_, Self>) {
        match end {
            End::Before => self.before = path,
            End::After => self.after = path,
        }
        self.refresh(cx);
        cx.notify();
    }
}

impl Choices {
    fn menu(&self, menu: PopupMenu) -> PopupMenu {
        let menu = if self.end == End::After {
            menu.item(self.now())
        } else {
            menu
        };
        let readings = self
            .readings
            .iter()
            .filter(|saved| Some(&saved.path) != self.other.as_ref());
        let menu = readings.fold(menu, |menu, saved| menu.item(self.reading(saved)));
        let menu = menu.separator();
        let menu = if self.end == End::Before {
            let comparer = self.comparer.clone();
            menu.item(
                PopupMenuItem::new(t!("shelf.open_file"))
                    .icon(Icon::new(IconName::FolderOpen))
                    .on_click(move |_, _, cx| {
                        // Só falha se a janela já fechou.
                        let _ = comparer.update(cx, |this, cx| this.choose_file(cx));
                    }),
            )
        } else {
            menu
        };
        menu.item(
            PopupMenuItem::new(t!("side.all"))
                .icon(Icon::new(IconName::Settings))
                .on_click(|_, window, cx| window.dispatch_action(Box::new(ShowReadings), cx)),
        )
    }

    fn icon(&self, path: Option<&PathBuf>, other: IconName) -> Icon {
        let is_chosen = self.chosen.as_ref() == path;
        Icon::new(if is_chosen { IconName::Check } else { other })
    }

    fn now(&self) -> PopupMenuItem {
        let comparer = self.comparer.clone();
        PopupMenuItem::new(t!("side.now"))
            .icon(self.icon(None, IconName::HardDrive))
            .on_click(move |_, window, cx| {
                let has_now = |this: &mut Comparer, cx: &mut Context<'_, Comparer>| {
                    this.choose(End::After, None, cx);
                    this.session.read(cx).taken().is_none()
                };
                // Com uma leitura antiga aberta, "agora" ainda precisa ser lido.
                if let Ok(false) = comparer.update(cx, has_now) {
                    window.dispatch_action(Box::new(CompareWithNow), cx);
                }
            })
    }

    fn reading(&self, saved: &Saved) -> PopupMenuItem {
        let (end, comparer, path) = (self.end, self.comparer.clone(), saved.path.clone());
        let date: SharedString = self.language.date_and_time(saved.info.details.taken).into();
        let size: SharedString = self.language.size(saved.info.disk).into();
        let label = format!("{date}, {size}");
        PopupMenuItem::element(move |_, cx| {
            let design = cx.design();
            h_flex()
                .w_full()
                .justify_between()
                .gap(design.digits(GAP))
                .child(date.clone())
                .child(div().text_color(design.colors.muted).child(size.clone()))
        })
        .accessibility_label(label)
        .icon(self.icon(Some(&saved.path), IconName::FileClock))
        .on_click(move |_, _, cx| {
            let path = path.clone();
            let _ = comparer.update(cx, |this, cx| this.choose(end, Some(path), cx));
        })
    }
}

/// Botão que abre uma leitura de outra pasta.
pub(super) fn file_button(comparer: &Entity<Comparer>, cx: &gpui_kit::App) -> impl IntoElement {
    let comparer = comparer.clone();
    button("open-reading-file", t!("shelf.open_file"), cx)
        .icon(Icon::new(IconName::FolderOpen))
        .on_click(move |_, _, cx| comparer.update(cx, |this, cx| this.choose_file(cx)))
}
