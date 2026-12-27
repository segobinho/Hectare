//! Início: escolher o que medir.

use crate::{
    Reader, Recent,
    disks::{Disks, place_name, used},
    options::fast_read_row,
};
use gpui_kit::{
    App, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, Subscription, TestSupportExt as _, Window,
    assets::IconName,
    component::{Icon, h_flex, v_flex},
    div,
    prelude::FluentBuilder as _,
};
use hectare_core::{ByteSize, Timestamp};
use hectare_design::{
    ActiveDesign as _, Corner, Part, Space, TextSize,
    components::{Tone, button, meter, notice_block, path_text, primary_button},
};
use hectare_scan::{Media, Volume};
use hectare_session::ShowReadings;
use rust_i18n::t;

/// Menor largura de um cartão, em algarismos.
const CARD: u16 = 30;
const MAX_COLUMNS: u16 = 3;

/// Tela inicial.
pub struct Home {
    reader: Entity<Reader>,
    _subscription: Subscription,
}

impl Home {
    /// Cria a tela.
    pub fn new(reader: Entity<Reader>, cx: &mut Context<'_, Self>) -> Self {
        let subscription = cx.observe(&reader, |_, _, cx| cx.notify());
        Self {
            reader,
            _subscription: subscription,
        }
    }

    fn cards(&self, window: &Window, cx: &App) -> Div {
        let design = cx.design();
        let reader = self.reader.read(cx);
        let volumes = reader.disks().list();
        let page = window.viewport_size().width - design.space(Space::Page) * 2.;
        let columns = (1..=MAX_COLUMNS)
            .rev()
            .find(|&columns| page >= design.digits(CARD) * f32::from(columns))
            .unwrap_or(1);
        div()
            .grid()
            .grid_cols(columns)
            .gap(design.space(Space::Medium))
            .children(
                volumes
                    .iter()
                    .enumerate()
                    .map(|(index, volume)| self.card(index, volume, cx)),
            )
    }

    fn card(&self, index: usize, volume: &Volume, cx: &App) -> Div {
        let design = cx.design();
        let colors = design.colors;
        let language = design.look.language;
        let used = used(volume);
        let last = self.reader.read(cx).preferences().last_read(&volume.root);
        let fraction = used.bytes() as f64 / volume.total.bytes().max(1) as f64;
        let id = SharedString::from(format!("read-disk-{index}"));
        let label = t!("home.read_disk");
        // Só um botão tem a cor de destaque.
        let read = if index == 0 {
            primary_button(id, label, cx)
        } else {
            button(id, label, cx)
        };
        let name = place_name(&volume.root);
        let (reader, root) = (self.reader.clone(), volume.root.clone());
        v_flex()
            .min_w_0()
            .gap(design.space(Space::Small))
            .p(design.space(Space::Large))
            .border_1()
            .border_color(colors.border)
            .rounded(design.corner(Corner::Large))
            .bg(colors.panel)
            .child(
                h_flex()
                    .gap(design.space(Space::Small))
                    .child(icon(disk_icon(volume), cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name.clone()),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_color(colors.muted)
                            .child(volume.file_system.clone()),
                    ),
            )
            .child(meter(fraction as f32, colors.divider, colors.fill, cx))
            .child(
                h_flex()
                    .justify_between()
                    .child(t!("home.used", size = language.size(used)).into_owned())
                    .child(
                        div()
                            .text_color(colors.muted)
                            .child(t!("home.free", size = language.size(volume.free)).into_owned()),
                    ),
            )
            .when_some(last, |this, last| {
                this.child(div().text_color(colors.muted).child(read_ago(last)))
            })
            .child(
                h_flex().child(
                    read.accessibility_label(t!("home.read_named", name = name))
                        .on_click(move |_, _, cx| {
                            reader.update(cx, |reader, cx| reader.read(root.clone(), cx));
                        }),
                ),
            )
    }

    fn recents(&self, cx: &App) -> Option<Div> {
        let recent = &self.reader.read(cx).preferences().recent;
        if recent.is_empty() {
            return None;
        }
        let design = cx.design();
        let muted = design.colors.muted;
        let head = line(cx)
            .text_color(muted)
            .child(div().flex_1().child(t!("recent.place").into_owned()))
            .child(cell(cx).child(t!("recent.size").into_owned()))
            .child(cell(cx).child(t!("recent.date").into_owned()));
        Some(
            v_flex()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t!("recent.title").into_owned()),
                )
                .child(head)
                .children(
                    recent
                        .iter()
                        .enumerate()
                        .map(|(index, recent)| self.recent(index, recent, cx)),
                ),
        )
    }

    fn recent(&self, index: usize, recent: &Recent, cx: &App) -> impl IntoElement + use<> {
        let design = cx.design();
        let language = design.look.language;
        let is_disk = recent.path.parent().is_none();
        let date = Timestamp::from_unix(i64::try_from(recent.read_at).unwrap_or(0));
        let date = date.map_or_else(String::new, |date| language.date(date));
        let name = place_name(&recent.path);
        let (reader, path) = (self.reader.clone(), recent.path.clone());
        let read = move |cx: &mut App| {
            reader.update(cx, |reader, cx| reader.read(path.clone(), cx));
        };
        let hover = design.colors.text.opacity(0.08);
        let focus = design.colors.focus;
        let row: Stateful<Div> = line(cx).id(("recent", index));
        row.role(gpui_kit::Role::Button)
            .aria_label(t!("home.read_named", name = name).into_owned())
            .tab_index(0)
            .rounded(design.corner(Corner::Small))
            .border_1()
            .border_color(gpui_kit::transparent_black())
            .cursor_pointer()
            .hover(|this| this.bg(hover))
            .focus_visible(move |this| this.border_color(focus))
            // Enter e espaço também chegam aqui.
            .on_click(move |_, _, cx| read(cx))
            .test_support()
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(design.space(Space::Small))
                    .child(icon(
                        if is_disk {
                            IconName::HardDrive
                        } else {
                            IconName::Folder
                        },
                        cx,
                    ))
                    .child(path_text(name)),
            )
            .child(cell(cx).child(language.size(ByteSize::new(recent.disk))))
            .child(cell(cx).child(date))
    }
}

impl Render for Home {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let design = cx.design();
        let failed = matches!(self.reader.read(cx).disks(), Disks::Failed);
        let reader = self.reader.clone();
        v_flex()
            .id("home")
            .size_full()
            .overflow_y_scroll()
            .p(design.space(Space::Page))
            .gap(design.space(Space::Large))
            .text_size(design.text(TextSize::Page))
            .child(
                div()
                    .text_size(design.text(TextSize::Title))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("home.title").into_owned()),
            )
            .child(self.cards(window, cx))
            .when(failed, |this| {
                this.child(notice_block(
                    Tone::Warning,
                    IconName::TriangleAlert,
                    t!("home.no_disks"),
                    t!("home.no_disks_detail"),
                    cx,
                ))
            })
            .when(cfg!(windows), |this| {
                let text = (t!("fast.home_title"), t!("fast.home_detail"));
                this.child(
                    fast_read_row(&self.reader, text, cx)
                        .border_t_1()
                        .flex_shrink_0(),
                )
            })
            .child(
                h_flex()
                    .flex_shrink_0()
                    .flex_wrap()
                    .gap(design.space(Space::Medium))
                    .child(
                        button("choose-folder", t!("home.choose_folder"), cx)
                            .icon(Icon::new(IconName::FolderOpen))
                            .on_click(move |_, _, cx| {
                                reader.update(cx, Reader::choose_folder);
                            }),
                    )
                    .child(
                        button("open-saved", t!("home.open_saved"), cx)
                            .icon(Icon::new(IconName::FileClock))
                            .on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(ShowReadings), cx);
                            }),
                    ),
            )
            .children(self.recents(cx))
    }
}

fn icon(name: IconName, cx: &App) -> Icon {
    let design = cx.design();
    Icon::new(name)
        .size(design.part(Part::Icon))
        .text_color(design.colors.muted)
}

const fn disk_icon(volume: &Volume) -> IconName {
    match volume.media {
        Media::Network => IconName::Folder,
        Media::Ssd | Media::Hdd | Media::Unknown => IconName::HardDrive,
    }
}

/// Linha da lista de recentes.
fn line(cx: &App) -> Div {
    let design = cx.design();
    h_flex()
        .w_full()
        .h(design.part(Part::Control))
        .flex_shrink_0()
        .px(design.space(Space::Small))
        .gap(design.space(Space::Medium))
}

/// Coluna de largura fixa, alinhada à direita.
fn cell(cx: &App) -> Div {
    div().flex_shrink_0().w(cx.design().digits(14)).text_right()
}

fn read_ago(recent: &Recent) -> String {
    match recent.days() {
        0 => t!("home.read_today"),
        1 => t!("home.read_yesterday"),
        days => t!("home.read_days", days = days),
    }
    .into_owned()
}
