//! A página "Leituras salvas".

use crate::{
    Shelf,
    ask::{ask_to_open_folder, ask_to_remove},
};
use gpui_kit::{
    App, Context, Div, Entity, FocusHandle, Focusable, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    assets::IconName,
    component::{
        Disableable as _, Icon,
        button::{Button, ButtonVariants as _},
        h_flex, v_flex,
    },
    div,
};
use hectare_core::ByteSize;
use hectare_design::{
    ActiveDesign as _, Part, Space, TextSize,
    components::{button, empty_state},
};
use hectare_snapshot::Saved;
use rust_i18n::t;

/// Larguras das colunas, em algarismos. O lugar fica com o resto.
const DATE: u16 = 24;
const SIZE: u16 = 14;
const ACTIONS: u16 = 22;

/// As leituras salvas neste computador, para abrir ou excluir.
pub struct SavedPage {
    shelf: Entity<Shelf>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    _subscription: Subscription,
}

impl SavedPage {
    /// Cria a página.
    pub fn new(shelf: Entity<Shelf>, cx: &mut Context<'_, Self>) -> Self {
        let subscription = cx.observe(&shelf, |_, _, cx| cx.notify());
        Self {
            shelf,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::default(),
            _subscription: subscription,
        }
    }

    fn top(&self, cx: &App) -> Div {
        let design = cx.design();
        let language = design.look.language;
        let shelf = self.shelf.read(cx);
        let saved = shelf.saved();
        let title = match saved.len() {
            0 => t!("saved.title.none"),
            1 => t!("saved.title.one"),
            count => t!("saved.title.many", count = language.count(count as u64)),
        };
        let size = ByteSize::new(saved.iter().map(|saved| saved.bytes).sum());
        let detail = match saved.len() {
            0 => t!("saved.detail.none"),
            1 => t!("saved.detail.one", size = language.size(size)),
            _ => t!("saved.detail.many", size = language.size(size)),
        };
        let folder = {
            let shelf = self.shelf.clone();
            button("open-folder", t!("saved.folder"), cx)
                .icon(Icon::new(IconName::FolderOpen))
                .disabled(saved.is_empty())
                .on_click(move |_, window, cx| ask_to_open_folder(&shelf, window, cx))
        };
        let file = {
            let shelf = self.shelf.clone();
            button("open-file", t!("shelf.open_file"), cx)
                .icon(Icon::new(IconName::FileClock))
                .disabled(shelf.read(cx).is_busy())
                .on_click(move |_, _, cx| {
                    shelf.update(cx, |shelf, cx| shelf.choose_file(Shelf::open, cx));
                })
        };
        h_flex()
            .flex_shrink_0()
            .w_full()
            .flex_wrap()
            .justify_between()
            .gap(design.space(Space::Medium))
            .child(
                v_flex()
                    .gap(design.space(Space::Hair))
                    .child(
                        div()
                            .text_size(design.text(TextSize::Title))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title.into_owned()),
                    )
                    .child(
                        div()
                            .text_color(design.colors.muted)
                            .child(detail.into_owned()),
                    ),
            )
            .child(
                h_flex()
                    .gap(design.space(Space::Small))
                    .child(folder)
                    .child(file),
            )
    }

    fn heading(cx: &App) -> Div {
        let design = cx.design();
        let title = |text: std::borrow::Cow<'_, str>| div().child(text.into_owned());
        line(
            [
                title(t!("column.place")),
                title(t!("column.read_at")),
                title(t!("column.size")),
                title(t!("column.archive")),
                div(),
            ],
            cx,
        )
        .text_color(design.colors.muted)
    }

    fn row(&self, index: usize, saved: &Saved, cx: &App) -> Div {
        let design = cx.design();
        let language = design.look.language;
        let shelf = self.shelf.read(cx);
        let is_disk = saved.info.details.volume.space.is_some();
        let icon = if is_disk {
            IconName::HardDrive
        } else {
            IconName::Folder
        };
        let name = shelf.name_of(saved);
        let date = language.date_and_time(saved.info.details.taken);
        let place = h_flex()
            .gap(design.space(Space::Small))
            .child(
                Icon::new(icon)
                    .size(design.part(Part::Icon))
                    .flex_shrink_0(),
            )
            .child(div().min_w_0().truncate().child(name.clone()));
        let open = {
            let (shelf, path) = (self.shelf.clone(), saved.path.clone());
            button(("open-saved", index), t!("saved.open"), cx)
                .accessibility_label(t!("saved.open_one", name = name, date = date))
                .disabled(shelf.read(cx).is_busy())
                .on_click(move |_, _, cx| {
                    shelf.update(cx, |shelf, cx| shelf.open(path.clone(), cx));
                })
        };
        let remove = {
            let (shelf, saved) = (self.shelf.clone(), saved.clone());
            Button::new(("remove-saved", index))
                .ghost()
                .icon(Icon::new(IconName::Trash))
                .h(design.part(Part::Control))
                .text_color(design.colors.muted)
                .accessibility_label(t!("saved.remove_one", name = name, date = date))
                .disabled(shelf.read(cx).is_busy())
                .on_click(move |_, window, cx| ask_to_remove(&shelf, &saved, window, cx))
        };
        let number = |size: ByteSize| div().child(language.size(size));
        line(
            [
                place,
                div().text_color(design.colors.muted).child(date.clone()),
                number(saved.info.disk),
                number(ByteSize::new(saved.bytes)),
                h_flex()
                    .justify_end()
                    .gap(design.space(Space::Small))
                    .child(open)
                    .child(remove),
            ],
            cx,
        )
        .min_h(design.part(Part::Row) + design.space(Space::Small))
    }
}

/// Uma linha, com as colunas sempre nos mesmos lugares.
fn line([place, date, size, bytes, actions]: [Div; 5], cx: &App) -> Div {
    let design = cx.design();
    let fixed = |cell: Div, digits: u16| -> Div {
        let width: Pixels = design.digits(digits);
        cell.flex_shrink_0().w(width)
    };
    h_flex()
        .w_full()
        .gap(design.space(Space::Medium))
        .child(place.flex_1().min_w_0())
        .child(fixed(date, DATE))
        .child(fixed(size, SIZE).text_right())
        .child(fixed(bytes, SIZE).text_right())
        .child(fixed(actions, ACTIONS))
}

impl Focusable for SavedPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SavedPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let notice = self.shelf.update(cx, |shelf, cx| shelf.notice(cx));
        let design = cx.design();
        let saved = self.shelf.read(cx).saved();
        let page = v_flex()
            .size_full()
            .track_focus(&self.focus)
            .children(notice)
            .child(
                div()
                    .flex_shrink_0()
                    .w_full()
                    .px(design.space(Space::Page))
                    .pt(design.space(Space::Page))
                    .child(self.top(cx)),
            );
        if saved.is_empty() {
            let (title, detail) = (t!("saved.empty.title"), t!("saved.empty.detail"));
            let empty = empty_state(IconName::FileClock, title, detail, cx);
            return page.child(div().flex_1().min_h_0().w_full().child(empty));
        }
        let rows = saved
            .iter()
            .enumerate()
            .map(|(index, saved)| self.row(index, saved, cx));
        page.child(
            div()
                .id("saved-readings")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .child(
                    v_flex()
                        .w_full()
                        .p(design.space(Space::Page))
                        .gap(design.space(Space::Hair))
                        .child(Self::heading(cx))
                        .children(rows)
                        .child(
                            div()
                                .pt(design.space(Space::Medium))
                                .text_color(design.colors.muted)
                                .child(SharedString::from(t!("saved.note"))),
                        ),
                ),
        )
    }
}
