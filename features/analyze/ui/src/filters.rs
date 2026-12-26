//! Filtros da busca: um menu para ligar cada um e um X para tirar.

use crate::search::SearchPage;
use gpui_kit::{
    AnyElement, App, ElementId, Entity, IntoElement as _, ParentElement as _, SharedString,
    Styled as _,
    assets::IconName,
    component::{
        Icon,
        button::{Button, ButtonVariants as _},
        h_flex,
        menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
    },
    div,
};
use hectare_analyze::{AgeFilter, Filter};
use hectare_core::{Age, ByteSize, FileKind, ItemPath, Unit};
use hectare_design::{ActiveDesign as _, Corner, Language, Part, Space, components::button};
use rust_i18n::t;

/// Uma condição que pode ser escolhida.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Condition {
    Kind(FileKind),
    LargerThan(ByteSize),
    Age(AgeFilter),
    Folder(ItemPath),
}

/// Um dos filtros, ligado ou não.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    Kind,
    Size,
    Age,
    Folder,
}

/// Na ordem da tela.
const SLOTS: [Slot; 4] = [Slot::Kind, Slot::Size, Slot::Age, Slot::Folder];

const SIZES: [ByteSize; 4] = [
    ByteSize::new(10 * Unit::Megabytes.bytes()),
    ByteSize::new(100 * Unit::Megabytes.bytes()),
    ByteSize::new(Unit::Gigabytes.bytes()),
    ByteSize::new(10 * Unit::Gigabytes.bytes()),
];

/// Os mesmos limites das faixas de idade, em dias.
const HALF_YEAR: u32 = 182;
const YEAR: u32 = 365;
const TWO_YEARS: u32 = 730;

/// Maior largura do nome de um filtro, em algarismos.
const LABEL: u16 = 24;

impl Condition {
    /// Põe a condição em `filter`, no lugar da que houver.
    pub(crate) fn apply(self, filter: &mut Filter) {
        match self {
            Self::Kind(kind) => filter.kind = Some(kind),
            Self::LargerThan(size) => filter.larger_than = Some(size),
            Self::Age(age) => filter.age = Some(age),
            Self::Folder(folder) => filter.folder = folder,
        }
    }

    fn label(&self, language: Language) -> SharedString {
        match self {
            Self::Kind(kind) => language.kind(*kind).into(),
            Self::LargerThan(size) => {
                let size = size.to_human();
                let size = format!("{} {}", size.whole(), size.unit().symbol());
                t!("search.larger", size = size).into()
            }
            Self::Age(AgeFilter::Within(age)) => language.age(*age).into(),
            Self::Age(AgeFilter::OlderThan(HALF_YEAR)) => t!("search.unchanged.half_year").into(),
            Self::Age(AgeFilter::OlderThan(YEAR)) => t!("search.unchanged.year").into(),
            Self::Age(AgeFilter::OlderThan(TWO_YEARS)) => t!("search.unchanged.two_years").into(),
            Self::Age(AgeFilter::OlderThan(days)) => {
                let days = language.count(u64::from(*days));
                t!("search.unchanged.days", days = days).into()
            }
            Self::Folder(folder) => {
                let name = String::from_utf8_lossy(folder.name());
                t!("search.folder", name = name).into()
            }
        }
    }
}

impl Slot {
    /// O que está escolhido, se o filtro está ligado.
    fn active(self, filter: &Filter) -> Option<Condition> {
        match self {
            Self::Kind => filter.kind.map(Condition::Kind),
            Self::Size => filter.larger_than.map(Condition::LargerThan),
            Self::Age => filter.age.map(Condition::Age),
            Self::Folder => {
                (!filter.folder.is_root()).then(|| Condition::Folder(filter.folder.clone()))
            }
        }
    }

    /// Desliga o filtro.
    pub(crate) fn clear(self, filter: &mut Filter) {
        match self {
            Self::Kind => filter.kind = None,
            Self::Size => filter.larger_than = None,
            Self::Age => filter.age = None,
            Self::Folder => filter.folder = ItemPath::root(),
        }
    }

    /// Grupos de opções do menu. Uma pasta é escolhida em outra tela.
    fn options(self) -> Vec<Vec<Condition>> {
        match self {
            Self::Kind => vec![FileKind::ALL.map(Condition::Kind).to_vec()],
            Self::Size => vec![SIZES.map(Condition::LargerThan).to_vec()],
            Self::Age => {
                let older = [HALF_YEAR, YEAR, TWO_YEARS].map(AgeFilter::OlderThan);
                vec![
                    older.map(Condition::Age).to_vec(),
                    Age::ALL
                        .map(|age| Condition::Age(AgeFilter::Within(age)))
                        .to_vec(),
                ]
            }
            Self::Folder => Vec::new(),
        }
    }

    fn title(self) -> Option<SharedString> {
        Some(match self {
            Self::Kind => t!("column.kind").into(),
            Self::Size => t!("column.size").into(),
            Self::Age => t!("column.modified").into(),
            Self::Folder => return None,
        })
    }

    const fn ids(self) -> [&'static str; 2] {
        match self {
            Self::Kind => ["filter-kind", "remove-kind"],
            Self::Size => ["filter-size", "remove-size"],
            Self::Age => ["filter-age", "remove-age"],
            Self::Folder => ["filter-folder", "remove-folder"],
        }
    }
}

/// Os filtros de `filter`. As escolhas vão para `page`.
pub(crate) fn filters(page: &Entity<SearchPage>, filter: &Filter, cx: &App) -> Vec<AnyElement> {
    let shown = SLOTS
        .into_iter()
        .filter_map(|slot| match slot.active(filter) {
            Some(condition) => Some(chip(page, slot, &condition, cx)),
            None => slot.title().map(|title| closed(page, slot, title, cx)),
        });
    shown.collect()
}

/// Filtro desligado: só o menu.
fn closed(page: &Entity<SearchPage>, slot: Slot, title: SharedString, cx: &App) -> AnyElement {
    let [id, _] = slot.ids();
    button(id, title, cx)
        .flex_shrink_0()
        .child("▾")
        .dropdown_menu(menu(page, slot, None))
        .into_any_element()
}

/// Filtro ligado: o nome abre o menu de novo, e o X desliga.
fn chip(page: &Entity<SearchPage>, slot: Slot, condition: &Condition, cx: &App) -> AnyElement {
    let design = cx.design();
    let colors = design.colors;
    let label = condition.label(design.look.language);
    let [id, remove] = slot.ids();
    let name = |id: ElementId| {
        Button::new(id)
            .text()
            .text_color(colors.text)
            .accessibility_label(label.clone())
            .child(
                div()
                    .max_w(design.digits(LABEL))
                    .truncate()
                    .child(label.clone()),
            )
    };
    let name = if slot == Slot::Folder {
        div()
            .child(label.clone())
            .max_w(design.digits(LABEL))
            .truncate()
            .into_any_element()
    } else {
        name(id.into())
            .dropdown_menu(menu(page, slot, Some(condition.clone())))
            .into_any_element()
    };
    let page = page.clone();
    h_flex()
        .flex_shrink_0()
        .h(design.part(Part::Control))
        .px(design.space(Space::Small))
        .gap(design.space(Space::Small))
        .rounded(design.corner(Corner::Control))
        .border_1()
        .border_color(colors.accent)
        .bg(colors.accent.opacity(0.25))
        .child(name)
        .child(
            Button::new(remove)
                .text()
                .text_color(colors.text)
                .icon(Icon::new(IconName::X).size(design.part(Part::Icon)))
                .accessibility_label(t!("search.remove", name = label))
                .on_click(move |_, _, cx| {
                    page.update(cx, |page, cx| page.change(|filter| slot.clear(filter), cx));
                }),
        )
        .into_any_element()
}

fn menu(
    page: &Entity<SearchPage>,
    slot: Slot,
    chosen: Option<Condition>,
) -> impl Fn(PopupMenu, &mut gpui_kit::Window, &mut gpui_kit::Context<'_, PopupMenu>) -> PopupMenu
+ 'static {
    let page = page.clone();
    move |mut menu, _, cx| {
        let language = cx.design().look.language;
        for (index, group) in slot.options().into_iter().enumerate() {
            if index > 0 {
                menu = menu.separator();
            }
            for condition in group {
                let page = page.clone();
                let item = PopupMenuItem::new(condition.label(language))
                    .checked(chosen.as_ref() == Some(&condition))
                    .on_click(move |_, _, cx| {
                        let condition = condition.clone();
                        page.update(cx, |page, cx| {
                            page.change(|filter| condition.apply(filter), cx);
                        });
                    });
                menu = menu.item(item);
            }
        }
        menu
    }
}
