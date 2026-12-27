//! O texto e o desenho de cada célula.

use super::{FileList, columns::FileColumn};
use crate::actions::{CopyPath, ShowSelected};
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, WeakEntity, Window,
    assets::IconName,
    component::{
        Icon, h_flex,
        menu::{PopupMenu, PopupMenuItem},
        table::{Column, TableDelegate, TableState},
        tooltip::Tooltip,
    },
    div,
    prelude::FluentBuilder as _,
};
use hectare_analyze::Hit;
use hectare_core::{ByteSize, Entry, FileKind, ItemPath, Tree};
use hectare_design::{
    ActiveDesign as _, Space,
    components::{cell_paddings, meter, path_text, sample},
};
use hectare_session::{Listed, RevealItem, Session, ToggleCleanup, ToggleSelected};
use rust_i18n::t;
use std::sync::Arc;

/// O que a tabela pronta precisa saber para desenhar.
pub(super) struct Files {
    session: Entity<Session>,
    list: WeakEntity<FileList>,
    tree: Option<Arc<Tree>>,
    hits: Arc<[Hit]>,
    pub(super) columns: Vec<(FileColumn, Pixels)>,
    pub(super) selected: Option<usize>,
}

impl Files {
    pub(super) fn new(
        session: Entity<Session>,
        list: WeakEntity<FileList>,
        columns: Vec<(FileColumn, Pixels)>,
    ) -> Self {
        Self {
            session,
            list,
            tree: None,
            hits: Arc::default(),
            columns,
            selected: None,
        }
    }

    pub(super) fn show(&mut self, tree: Option<Arc<Tree>>, hits: Arc<[Hit]>) {
        self.tree = tree;
        self.hits = hits;
        self.selected = None;
    }

    pub(super) fn is_empty(&self) -> bool {
        self.hits.is_empty()
    }

    fn entry(&self, row: usize) -> Option<Entry<'_>> {
        self.tree.as_ref()?.get(self.hits.get(row)?.id)
    }

    pub(super) fn path(&self, row: usize) -> Option<ItemPath> {
        self.tree.as_ref()?.item_path(self.hits.get(row)?.id)
    }

    fn folder(&self, row: usize, cx: &App) -> Option<String> {
        self.session.read(cx).full_path(&self.path(row)?.parent()?)
    }

    /// Texto de uma célula, também lido em voz alta por leitores de tela.
    fn text(&self, row: usize, column: usize, cx: &App) -> Option<SharedString> {
        let (column, _) = self.columns.get(column)?;
        let language = cx.design().look.language;
        let entry = self.entry(row)?;
        Some(match column {
            FileColumn::Rank => language.count(row as u64 + 1).into(),
            FileColumn::Name => String::from_utf8_lossy(entry.name()).into_owned().into(),
            FileColumn::Folder => self.folder(row, cx)?.into(),
            FileColumn::Bar => return None,
            FileColumn::Size => language.size(entry.disk()).into(),
            FileColumn::Share => {
                let total = self.tree.as_ref()?.root().disk();
                language.percent(entry.disk(), total).into()
            }
            FileColumn::Modified => language.date(entry.modified()?).into(),
        })
    }

    fn name_cell(&self, row: usize, text: SharedString, cx: &App) -> AnyElement {
        let design = cx.design();
        let kind = self
            .entry(row)
            .map_or(FileKind::Other, |entry| FileKind::of(&entry));
        let color = design.colors.chart.kinds[kind as usize].fill;
        h_flex()
            .size_full()
            .gap(design.space(Space::Small))
            .child(sample(color, None, cx))
            .child(hinted(
                ("name", row),
                div().truncate().child(text.clone()),
                text,
            ))
            .into_any_element()
    }

    fn folder_cell(&self, row: usize, text: SharedString, cx: &App) -> AnyElement {
        let muted = cx.design().colors.muted;
        h_flex()
            .size_full()
            // O texto pode encostar na borda da coluna, e a barra vem logo depois.
            .pr(cx.design().space(Space::Medium))
            .when(self.selected != Some(row), |this| this.text_color(muted))
            .child(hinted(("folder", row), path_text(text.clone()), text))
            .into_any_element()
    }

    fn bar_cell(&self, row: usize, cx: &App) -> AnyElement {
        let colors = cx.design().colors;
        let (track, fill) = if self.selected == Some(row) {
            (colors.selection_text.opacity(0.25), colors.selection_text)
        } else {
            (colors.divider, colors.fill)
        };
        let size = |row: usize| self.hits.get(row).map_or(ByteSize::ZERO, |hit| hit.disk);
        // A lista começa pelo maior.
        let fraction = size(row).bytes() as f64 / size(0).bytes().max(1) as f64;
        h_flex()
            .size_full()
            .child(meter(fraction as f32, track, fill, cx))
            .into_any_element()
    }
}

/// Um texto que pode não caber, com ele inteiro na dica.
fn hinted(id: (&'static str, usize), text: Div, full: SharedString) -> Stateful<Div> {
    text.min_w_0()
        .id(id)
        .tooltip(move |window, cx| Tooltip::new(full.clone()).build(window, cx))
}

impl TableDelegate for Files {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.hits.len()
    }

    fn column(&self, index: usize, cx: &App) -> Column {
        let (column, width) = self.columns[index];
        let base = Column::new(format!("{column:?}"), column.title())
            .width(width)
            .min_width(width)
            .max_width(width)
            .resizable(false)
            .movable(false)
            .paddings(cell_paddings(index, self.columns.len(), cx));
        if column.is_number() {
            base.text_right()
        } else {
            base
        }
    }

    fn render_th(
        &mut self,
        index: usize,
        _: &mut Window,
        cx: &mut Context<'_, TableState<Self>>,
    ) -> impl IntoElement {
        let (column, _) = self.columns[index];
        h_flex()
            .size_full()
            .when(column.is_number(), |this| this.justify_end())
            .text_color(cx.design().colors.muted)
            .child(column.title())
    }

    fn render_tr(
        &mut self,
        row: usize,
        _: &mut Window,
        cx: &mut Context<'_, TableState<Self>>,
    ) -> Stateful<Div> {
        let colors = cx.design().colors;
        div()
            .id(("row", row))
            .when(self.selected == Some(row), |this| {
                this.text_color(colors.selection_text)
            })
    }

    fn render_td(
        &mut self,
        row: usize,
        index: usize,
        _: &mut Window,
        cx: &mut Context<'_, TableState<Self>>,
    ) -> impl IntoElement {
        let (column, _) = self.columns[index];
        let text = self.text(row, index, cx).unwrap_or_default();
        match column {
            FileColumn::Name => self.name_cell(row, text, cx),
            FileColumn::Folder => self.folder_cell(row, text, cx),
            FileColumn::Bar => self.bar_cell(row, cx),
            _ => h_flex()
                .size_full()
                .when(column.is_number(), |this| this.justify_end())
                .child(text)
                .into_any_element(),
        }
    }

    fn cell_label(&self, row: usize, index: usize, cx: &App) -> Option<SharedString> {
        self.text(row, index, cx)
    }

    fn context_menu(
        &mut self,
        row: usize,
        menu: PopupMenu,
        _: &mut Window,
        cx: &mut Context<'_, TableState<Self>>,
    ) -> PopupMenu {
        let Some(path) = self.path(row) else {
            return menu;
        };
        let (show, copy) = (self.list.clone(), self.list.clone());
        let (shown, copied) = (path.clone(), path.clone());
        let session = self.session.read(cx);
        let can_clean = session.can_clean();
        let listed = session.cleanup().status(&path);
        menu.item(
            PopupMenuItem::new(t!("menu.show"))
                .icon(Icon::new(IconName::CornerDownRight))
                .action(Box::new(ShowSelected))
                .on_click(move |_, _, cx| {
                    // Só falha se a janela já fechou.
                    let _ = show.update(cx, |list, cx| list.open(Some(shown.clone()), cx));
                }),
        )
        .item({
            let reveal = RevealItem(path.clone());
            PopupMenuItem::new(t!("menu.reveal"))
                .icon(Icon::new(IconName::ExternalLink))
                .on_click(move |_, window, cx| {
                    window.dispatch_action(Box::new(reveal.clone()), cx);
                })
        })
        .item(
            PopupMenuItem::new(t!("menu.copy_path"))
                .icon(Icon::new(IconName::Copy))
                .action(Box::new(CopyPath))
                .on_click(move |_, _, cx| {
                    let _ = copy.update(cx, |list, cx| list.copy(&copied, cx));
                }),
        )
        .item({
            let label = if listed == Listed::No {
                t!("menu.cleanup_add")
            } else {
                t!("menu.cleanup_remove")
            };
            PopupMenuItem::new(label)
                .icon(Icon::new(IconName::Trash))
                .action(Box::new(ToggleSelected))
                // O que está dentro de uma pasta da lista só sai com ela.
                .disabled(!can_clean || listed == Listed::Inside)
                .on_click(move |_, window, cx| {
                    window.dispatch_action(Box::new(ToggleCleanup(path.clone())), cx);
                })
        })
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        _: &mut Context<'_, TableState<Self>>,
    ) -> impl IntoElement {
        // A página diz por que não há nada.
        div()
    }

    fn render_last_empty_col(
        &mut self,
        _: &mut Window,
        _: &mut Context<'_, TableState<Self>>,
    ) -> impl IntoElement {
        // As colunas já ocupam a largura toda.
        div()
    }
}
