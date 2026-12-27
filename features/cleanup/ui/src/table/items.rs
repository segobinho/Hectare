//! As células da tabela.

use super::{ItemColumn, check, name_of, remove};
use crate::{report::reason_text, rows::Row};
use gpui_kit::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Window,
    assets::IconName,
    component::{
        Icon,
        button::{Button, ButtonVariants as _},
        checkbox::Checkbox,
        h_flex,
        table::{Column, TableDelegate, TableState},
        tooltip::Tooltip,
    },
    div,
    prelude::FluentBuilder as _,
};
use hectare_design::{
    ActiveDesign as _, Part, Space,
    components::{cell_paddings, path_text, sample},
};
use hectare_session::Session;
use rust_i18n::t;

pub(super) struct Items {
    pub(super) session: Entity<Session>,
    pub(super) rows: Vec<Row>,
    pub(super) columns: Vec<(ItemColumn, Pixels)>,
    pub(super) selected: Option<usize>,
}

impl Items {
    /// Texto de uma célula, também lido em voz alta por leitores de tela.
    fn text(&self, row: usize, column: usize, cx: &App) -> Option<SharedString> {
        let (column, _) = self.columns.get(column)?;
        let language = cx.design().look.language;
        let row = self.rows.get(row)?;
        Some(match column {
            ItemColumn::Check | ItemColumn::Remove => return None,
            ItemColumn::Name => name_of(&row.item),
            ItemColumn::Folder => {
                let folder = row.item.parent()?;
                self.session.read(cx).full_path(&folder)?.into()
            }
            ItemColumn::Reason => reason_text(row.reason?),
            ItemColumn::Size => language.size(row.size).into(),
            ItemColumn::Modified => language.date(row.modified?).into(),
        })
    }

    fn check_cell(&self, index: usize, row: &Row) -> AnyElement {
        let (session, item) = (self.session.clone(), row.item.clone());
        h_flex()
            .size_full()
            .child(
                Checkbox::new(("check", index))
                    .checked(row.is_checked)
                    .accessibility_label(t!("list.check", name = name_of(&row.item)))
                    .on_change(move |&checked, _, cx| check(&session, &item, checked, cx)),
            )
            .into_any_element()
    }

    fn remove_cell(&self, index: usize, row: &Row, cx: &App) -> AnyElement {
        let (session, item) = (self.session.clone(), row.item.clone());
        let label = t!("list.remove", name = name_of(&row.item));
        h_flex()
            .size_full()
            .justify_end()
            .child(
                Button::new(("remove", index))
                    .ghost()
                    .icon(Icon::new(IconName::X))
                    .size(cx.design().part(Part::Control) - cx.design().space(Space::Small))
                    .accessibility_label(label)
                    .on_click(move |_, _, cx| remove(&session, &item, cx)),
            )
            .into_any_element()
    }

    fn name_cell(&self, row: &Row, text: SharedString, cx: &App) -> AnyElement {
        let design = cx.design();
        let color = row.kind.map_or(design.colors.border, |kind| {
            design.colors.chart.kinds[kind as usize].fill
        });
        h_flex()
            .size_full()
            .gap(design.space(Space::Small))
            .child(sample(color, None, cx))
            .child(div().min_w_0().truncate().child(text))
            .into_any_element()
    }
}

impl TableDelegate for Items {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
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
    ) -> Stateful<gpui_kit::Div> {
        let colors = cx.design().colors;
        div()
            .id(("cleanup-row", row))
            .when(self.selected == Some(row), |this| {
                this.text_color(colors.selection_text)
            })
    }

    fn render_td(
        &mut self,
        index: usize,
        column: usize,
        _: &mut Window,
        cx: &mut Context<'_, TableState<Self>>,
    ) -> impl IntoElement {
        let Some(row) = self.rows.get(index) else {
            return div().into_any_element();
        };
        let text = self.text(index, column, cx).unwrap_or_default();
        let muted = cx.design().colors.muted;
        let is_selected = self.selected == Some(index);
        match self.columns[column].0 {
            ItemColumn::Check => self.check_cell(index, row),
            ItemColumn::Remove => self.remove_cell(index, row, cx),
            ItemColumn::Name => self.name_cell(row, text, cx),
            ItemColumn::Folder | ItemColumn::Reason => h_flex()
                .size_full()
                .pr(cx.design().space(Space::Medium))
                .when(!is_selected, |this| this.text_color(muted))
                .child(
                    path_text(text.clone())
                        .id(("cell", index * self.columns.len() + column))
                        .tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx)),
                )
                .into_any_element(),
            ItemColumn::Size | ItemColumn::Modified => h_flex()
                .size_full()
                .justify_end()
                .child(text)
                .into_any_element(),
        }
    }

    fn cell_label(&self, row: usize, index: usize, cx: &App) -> Option<SharedString> {
        self.text(row, index, cx)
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
