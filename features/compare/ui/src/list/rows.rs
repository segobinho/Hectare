//! O texto e o desenho de cada célula.

use super::{
    ChangeList, Layout, OpenItem,
    columns::{ChangeColumn, fit},
    menu::{copy_item, item_menu},
};
use crate::changes::Compared;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, Hsla, InteractiveElement as _, IntoElement,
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
    relative,
};
use hectare_core::ItemPath;
use hectare_design::{
    ActiveDesign as _, Corner, Part, Space,
    components::{cell_paddings, path_text},
};
use hectare_session::Session;
use hectare_snapshot::{Change, Row};
use rust_i18n::t;
use std::sync::Arc;

/// O que a tabela pronta precisa saber para desenhar.
pub(super) struct Rows {
    session: Entity<Session>,
    list: WeakEntity<ChangeList>,
    compared: Option<Arc<Compared>>,
    layout: Layout,
    rows: Arc<[Row]>,
    pub(super) columns: Vec<(ChangeColumn, Pixels)>,
    pub(super) selected: Option<usize>,
}

impl Rows {
    pub(super) fn new(
        session: Entity<Session>,
        list: WeakEntity<ChangeList>,
        available: Pixels,
        cx: &App,
    ) -> Self {
        let layout = Layout::default();
        Self {
            session,
            list,
            compared: None,
            layout,
            rows: Arc::default(),
            columns: fit(layout, available, cx.design()),
            selected: None,
        }
    }

    pub(super) fn show(
        &mut self,
        layout: Layout,
        compared: Option<Arc<Compared>>,
        rows: Arc<[Row]>,
    ) {
        self.layout = layout;
        self.compared = compared;
        self.rows = rows;
        self.selected = None;
    }

    pub(super) const fn layout(&self) -> Layout {
        self.layout
    }

    fn title(&self, column: ChangeColumn) -> SharedString {
        column.title(self.is_now())
    }

    /// Indica se a leitura nova é o que há no disco.
    pub(super) fn is_now(&self) -> bool {
        super::is_now(&self.compared)
    }

    pub(super) fn row(&self, row: usize) -> Option<Row> {
        self.rows.get(row).copied()
    }

    pub(super) fn path(&self, row: usize) -> Option<ItemPath> {
        self.compared.as_ref()?.path(self.rows.get(row)?.item)
    }

    /// Linha de um item, que pode não existir mais.
    pub(super) fn position(&self, path: &ItemPath) -> Option<usize> {
        let compared = self.compared.as_ref()?;
        let after = compared.after.tree.find(path);
        let before = compared.before.tree.find(path);
        let is_found = |row: &Row| {
            let is_new = after.is_some() && row.item.after == after;
            is_new || (row.item.after.is_none() && before.is_some() && row.item.before == before)
        };
        self.rows.iter().position(is_found)
    }

    /// Texto de uma célula, também lido em voz alta por leitores de tela.
    fn text(&self, row: usize, column: usize, cx: &App) -> Option<SharedString> {
        let (column, _) = self.columns.get(column)?;
        let language = cx.design().look.language;
        let item = self.rows.get(row)?;
        let compared = self.compared.as_ref()?;
        let comparison = &compared.comparison;
        Some(match column {
            ChangeColumn::Item | ChangeColumn::File => {
                let name = comparison.entry(item.item)?.name();
                String::from_utf8_lossy(name).into_owned().into()
            }
            ChangeColumn::Folder => {
                let folder = self.path(row)?.parent()?;
                self.session.read(cx).full_path(&folder)?.into()
            }
            ChangeColumn::Bar | ChangeColumn::Change => change_name(item.change),
            ChangeColumn::Before => {
                item.item.before?;
                language.size(comparison.size_before(item.item)).into()
            }
            ChangeColumn::After => {
                item.item.after?;
                language.size(comparison.size_after(item.item)).into()
            }
            ChangeColumn::Difference => match item.change {
                Change::Unknown => return None,
                Change::Same => t!("change.same").to_lowercase().into(),
                _ => language.difference(item.difference).into(),
            },
        })
    }

    fn name_cell(&self, row: usize, text: SharedString, cx: &App) -> AnyElement {
        let design = cx.design();
        let is_folder = self
            .compared
            .as_ref()
            .zip(self.rows.get(row))
            .is_some_and(|(compared, row)| compared.is_folder(row.item));
        let icon = if is_folder {
            IconName::Folder
        } else {
            IconName::File
        };
        h_flex()
            .size_full()
            .gap(design.space(Space::Small))
            .child(
                Icon::new(icon)
                    .size(design.part(Part::Icon))
                    .flex_shrink_0(),
            )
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
            // O texto pode encostar na borda da coluna, e o ícone vem logo depois.
            .pr(cx.design().space(Space::Medium))
            .when(self.selected != Some(row), |this| this.text_color(muted))
            .child(hinted(("folder", row), path_text(text.clone()), text))
            .into_any_element()
    }

    /// Cor de uma mudança. Na linha selecionada, só o desenho a diferencia.
    fn color(&self, row: usize, change: Change, cx: &App) -> Hsla {
        let colors = cx.design().colors;
        if self.selected == Some(row) {
            return colors.selection_text;
        }
        match change {
            Change::New | Change::Grew => colors.chart.changes[0].fill,
            Change::Shrank | Change::Gone => colors.success,
            Change::Same | Change::Unknown => colors.muted,
        }
    }

    fn change_cell(&self, row: usize, text: SharedString, cx: &App) -> AnyElement {
        let design = cx.design();
        let change = self.rows.get(row).map_or(Change::Same, |row| row.change);
        let icon = match change {
            Change::New => IconName::Plus,
            Change::Grew => IconName::ArrowUp,
            Change::Shrank => IconName::ArrowDown,
            Change::Gone | Change::Same | Change::Unknown => IconName::Minus,
        };
        h_flex()
            .size_full()
            .gap(design.space(Space::Small))
            .child(
                Icon::new(icon)
                    .size(design.part(Part::Icon))
                    .flex_shrink_0()
                    .text_color(self.color(row, change, cx)),
            )
            .child(text)
            .into_any_element()
    }

    /// Barra que sai do meio: para a direita o que cresceu, e para a esquerda o
    /// que diminuiu.
    fn bar_cell(&self, row: usize, text: SharedString, cx: &App) -> AnyElement {
        let design = cx.design();
        let Some(item) = self.rows.get(row) else {
            return div().into_any_element();
        };
        let color = self.color(row, item.change, cx);
        if item.change == Change::Unknown {
            let cell = h_flex().size_full().justify_center().text_color(color);
            return cell.child(text).into_any_element();
        }
        // A lista começa pela maior diferença.
        let largest = self
            .rows
            .first()
            .map_or(1, |row| row.difference.unsigned_abs());
        let fraction = item.difference.unsigned_abs() as f64 / largest.max(1) as f64;
        let bar = |is_shown: bool| {
            div()
                .h(design.part(Part::Meter))
                .rounded(design.corner(Corner::Small))
                .when(is_shown, |this| {
                    this.w(relative(fraction as f32))
                        .min_w(design.part(Part::Mark))
                        .bg(color)
                })
        };
        let half = || h_flex().flex_1().h_full();
        h_flex()
            .size_full()
            .px(design.space(Space::Medium))
            .child(half().justify_end().child(bar(item.difference < 0)))
            .child(
                div()
                    .flex_shrink_0()
                    .w(design.space(Space::Hair) / 2.)
                    .h(design.part(Part::Icon))
                    .bg(color.opacity(0.4)),
            )
            .child(half().child(bar(item.difference > 0)))
            .into_any_element()
    }
}

pub(crate) fn change_name(change: Change) -> SharedString {
    match change {
        Change::New => t!("change.new"),
        Change::Grew => t!("change.grew"),
        Change::Shrank => t!("change.shrank"),
        Change::Gone => t!("change.gone"),
        Change::Same => t!("change.same"),
        Change::Unknown => t!("change.unknown"),
    }
    .into()
}

/// Um texto que pode não caber, com ele inteiro na dica.
fn hinted(id: (&'static str, usize), text: Div, full: SharedString) -> Stateful<Div> {
    text.min_w_0()
        .id(id)
        .tooltip(move |window, cx| Tooltip::new(full.clone()).build(window, cx))
}

impl TableDelegate for Rows {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, index: usize, cx: &App) -> Column {
        let (column, width) = self.columns[index];
        let base = Column::new(format!("{column:?}"), self.title(column))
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
            // O título fica sobre a linha de onde as barras saem.
            .when(column == ChangeColumn::Bar, |this| this.justify_center())
            .text_color(cx.design().colors.muted)
            .child(self.title(column))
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
            ChangeColumn::Item | ChangeColumn::File => self.name_cell(row, text, cx),
            ChangeColumn::Folder => self.folder_cell(row, text, cx),
            ChangeColumn::Bar => self.bar_cell(row, text, cx),
            ChangeColumn::Change => self.change_cell(row, text, cx),
            ChangeColumn::Before | ChangeColumn::After | ChangeColumn::Difference => h_flex()
                .size_full()
                .justify_end()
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
        let (Some(path), Some(item), Some(compared)) =
            (self.path(row), self.row(row), &self.compared)
        else {
            return menu;
        };
        if item.item.after.is_none() {
            return menu.item(copy_item(&self.session, path));
        }
        let is_folder = compared.is_folder(item.item);
        let list = self.list.clone();
        let menu = menu.when(!is_folder && compared.is_now(), |menu| {
            menu.item(
                PopupMenuItem::new(t!("menu.show"))
                    .icon(Icon::new(IconName::CornerDownRight))
                    .on_click(move |_, _, cx| {
                        // Só falha se a janela já fechou.
                        let _ = list.update(cx, |_, cx| cx.emit(OpenItem(item.item)));
                    }),
            )
        });
        item_menu(menu, &self.session, path, is_folder, cx)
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
