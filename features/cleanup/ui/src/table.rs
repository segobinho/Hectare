//! Tabela de itens, igual na lista de limpeza e no que ficou.

use crate::{
    actions::{LIST, RemoveFromList, ToggleCheck},
    rows::Row,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Render, SharedString, Styled as _, Subscription,
    Window,
    component::{
        ElementExt as _, Sizable as _, Size,
        table::{DataTable, TableEvent, TableState},
    },
    div,
    prelude::FluentBuilder as _,
};
use hectare_core::ItemPath;
use hectare_design::{ActiveDesign as _, Design, Part, Space, TextSize};
use hectare_session::Session;
use items::Items;
use rust_i18n::t;

mod items;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ItemColumn {
    Check,
    Name,
    Folder,
    Reason,
    Size,
    Modified,
    Remove,
}

/// Quais colunas a tabela tem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Layout {
    /// A lista de limpeza, que dá para mudar.
    List,
    /// O que ficou, com o motivo.
    Left,
}

impl Layout {
    const fn columns(self) -> &'static [ItemColumn] {
        match self {
            Self::List => &[
                ItemColumn::Check,
                ItemColumn::Name,
                ItemColumn::Folder,
                ItemColumn::Size,
                ItemColumn::Modified,
                ItemColumn::Remove,
            ],
            Self::Left => &[
                ItemColumn::Name,
                ItemColumn::Folder,
                ItemColumn::Reason,
                ItemColumn::Size,
            ],
        }
    }
}

impl ItemColumn {
    fn title(self) -> SharedString {
        match self {
            Self::Check | Self::Remove => SharedString::default(),
            Self::Name => t!("column.name").into(),
            Self::Folder => t!("column.folder").into(),
            Self::Reason => t!("column.reason").into(),
            Self::Size => t!("column.size").into(),
            Self::Modified => t!("column.modified").into(),
        }
    }

    const fn is_number(self) -> bool {
        matches!(self, Self::Size | Self::Modified)
    }

    /// Algarismos que cabem nas colunas que não crescem.
    const fn digits(self) -> Option<u16> {
        match self {
            Self::Name | Self::Folder | Self::Reason => None,
            Self::Check => Some(4),
            Self::Size => Some(12),
            Self::Modified => Some(13),
            Self::Remove => Some(6),
        }
    }
}

/// As colunas dividem o que sobra das de largura fixa.
fn fit(layout: Layout, available: Pixels, design: &Design) -> Vec<(ItemColumn, Pixels)> {
    let columns = layout.columns();
    let fixed = |column: ItemColumn| {
        let digits = column.digits()?;
        Some(design.digits(digits) + design.space(Space::Small))
    };
    let used = columns.iter().filter_map(|column| fixed(*column));
    let left = (available - used.fold(Pixels::ZERO, |sum, width| sum + width)).max(Pixels::ZERO);
    let growing = columns.iter().filter(|column| column.digits().is_none());
    let share = (left / growing.count().max(1) as f32).floor();
    columns
        .iter()
        .map(|&column| (column, fixed(column).unwrap_or(share)))
        .collect()
}

/// A tabela. Só as linhas à vista viram texto.
pub(crate) struct ItemTable {
    session: Entity<Session>,
    table: Entity<TableState<Items>>,
    layout: Layout,
    available: Pixels,
    _subscriptions: [Subscription; 2],
}

impl ItemTable {
    pub(crate) fn new(
        session: Entity<Session>,
        layout: Layout,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let available = window.viewport_size().width;
        let table = cx.new(|cx| {
            let items = Items {
                session: session.clone(),
                rows: Vec::new(),
                columns: fit(layout, available, cx.design()),
                selected: None,
            };
            TableState::new(items, window, cx)
                .col_movable(false)
                .col_resizable(false)
                .col_selectable(false)
                .sortable(false)
        });
        let subscriptions = [
            cx.subscribe(&table, |_, table, event: &TableEvent, cx| {
                if let TableEvent::SelectRow(row) = *event {
                    table.update(cx, |table, _| table.delegate_mut().selected = Some(row));
                    cx.notify();
                }
            }),
            // Trocar o tema ou o idioma muda as larguras e os títulos.
            cx.observe_global::<Design>(|this, cx| {
                let available = std::mem::take(&mut this.available);
                this.resize(available, cx);
            }),
        ];
        Self {
            session,
            table,
            layout,
            available,
            _subscriptions: subscriptions,
        }
    }

    /// Troca as linhas. A seleção fica na mesma posição, para apagar várias
    /// seguidas com o teclado.
    pub(crate) fn show(&self, rows: Vec<Row>, cx: &mut Context<'_, Self>) {
        self.table.update(cx, |table, cx| {
            let last = rows.len().checked_sub(1);
            let items = table.delegate_mut();
            items.rows = rows;
            let selected = items.selected.zip(last).map(|(row, last)| row.min(last));
            items.selected = selected;
            match selected {
                Some(row) => table.set_selected_row(row, cx),
                None => table.clear_selection(cx),
            }
            cx.notify();
        });
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn rows<'a>(&self, cx: &'a App) -> &'a [Row] {
        &self.table.read(cx).delegate().rows
    }

    fn selected(&self, cx: &App) -> Option<Row> {
        let items = self.table.read(cx).delegate();
        items.rows.get(items.selected?).cloned()
    }

    fn resize(&mut self, available: Pixels, cx: &mut Context<'_, Self>) {
        if self.available == available {
            return;
        }
        self.available = available;
        let layout = self.layout;
        self.table.update(cx, |table, cx| {
            table.delegate_mut().columns = fit(layout, available, cx.design());
            table.refresh(cx);
            cx.notify();
        });
    }
}

impl Focusable for ItemTable {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.table.focus_handle(cx)
    }
}

impl Render for ItemTable {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let row = cx.design().part(Part::Row);
        let this = cx.entity();
        div()
            .id("cleanup-items")
            .when(self.layout == Layout::List, |table| {
                table
                    .key_context(LIST)
                    .on_action(cx.listener(|this, _: &ToggleCheck, _, cx| {
                        if let Some(row) = this.selected(cx) {
                            check(&this.session, &row.item, !row.is_checked, cx);
                        }
                    }))
                    .on_action(cx.listener(|this, _: &RemoveFromList, _, cx| {
                        if let Some(row) = this.selected(cx) {
                            remove(&this.session, &row.item, cx);
                        }
                    }))
            })
            .size_full()
            .bg(cx.design().colors.panel)
            .text_size(cx.design().text(TextSize::Body))
            .on_prepaint(move |bounds, window, cx| {
                if this.read(cx).available == bounds.size.width {
                    return;
                }
                // Durante o desenho, o pedido de desenhar de novo se perderia.
                let this = this.clone();
                window.defer(cx, move |_, cx| {
                    this.update(cx, |this, cx| this.resize(bounds.size.width, cx));
                });
            })
            .child(
                DataTable::new(&self.table)
                    .bordered(false)
                    .with_size(Size::Size(row)),
            )
    }
}

fn check(session: &Entity<Session>, item: &ItemPath, checked: bool, cx: &mut App) {
    session.update(cx, |session, cx| {
        session.check_for_cleanup(item, checked, cx);
    });
}

fn remove(session: &Entity<Session>, item: &ItemPath, cx: &mut App) {
    session.update(cx, |session, cx| session.remove_from_cleanup(item, cx));
}

pub(crate) fn name_of(item: &ItemPath) -> SharedString {
    String::from_utf8_lossy(item.name()).into_owned().into()
}
