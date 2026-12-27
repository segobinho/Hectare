//! Lista do que mudou, por pasta ou por arquivo.

use crate::{actions::LIST, changes::Compared};
use columns::fit;
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, Styled as _,
    Subscription, Window,
    component::{
        ElementExt as _, Sizable as _, Size,
        table::{DataTable, TableEvent, TableState},
    },
    div,
};
use hectare_core::ItemPath;
use hectare_design::{ActiveDesign as _, Design, Part, TextSize};
use hectare_session::{CopyPath, EnterFolder, LeaveFolder, Session, copy_path};
use hectare_snapshot::{Pair, Row};
use rows::Rows;
use std::sync::Arc;

pub(crate) use columns::Layout;
pub(crate) use menu::item_menu;
pub(crate) use rows::change_name;

mod columns;
mod menu;
mod rows;

/// A pessoa quer abrir este item.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OpenItem(pub Pair);

/// A lista. Só as linhas à vista viram texto.
pub(crate) struct ChangeList {
    session: Entity<Session>,
    table: Entity<TableState<Rows>>,
    available: Pixels,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<OpenItem> for ChangeList {}

impl ChangeList {
    pub(crate) fn new(
        session: Entity<Session>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let available = window.viewport_size().width;
        let this = cx.weak_entity();
        let table = cx.new(|cx| {
            let rows = Rows::new(session.clone(), this, available, cx);
            TableState::new(rows, window, cx)
                .col_movable(false)
                .col_resizable(false)
                .col_selectable(false)
                .sortable(false)
        });
        let subscriptions = [
            cx.subscribe(&table, Self::on_table_event),
            // Trocar o tema ou o idioma muda as larguras e os títulos.
            cx.observe_global::<Design>(|this, cx| {
                let available = std::mem::take(&mut this.available);
                this.resize(available, cx);
            }),
        ];
        Self {
            session,
            table,
            available,
            _subscriptions: subscriptions,
        }
    }

    /// Troca o que está na lista. `selected` continua marcado se estiver nela.
    pub(crate) fn show(
        &mut self,
        layout: Layout,
        compared: Option<Arc<Compared>>,
        rows: Arc<[Row]>,
        selected: Option<&ItemPath>,
        cx: &mut Context<'_, Self>,
    ) {
        let available = self.available;
        self.table.update(cx, |table, cx| {
            let state = table.delegate_mut();
            let is_new = state.layout() != layout || state.is_now() != is_now(&compared);
            if is_new {
                state.columns = fit(layout, available, cx.design());
            }
            state.show(layout, compared, rows);
            let row = selected.and_then(|path| table.delegate().position(path));
            if is_new {
                table.refresh(cx);
            }
            if let Some(row) = row {
                table.delegate_mut().selected = Some(row);
                table.set_selected_row(row, cx);
            } else {
                table.clear_selection(cx);
                table.scroll_to_row(0, cx);
            }
            cx.notify();
        });
        cx.notify();
    }

    /// Item selecionado.
    pub(crate) fn selected(&self, cx: &App) -> Option<Row> {
        let rows = self.table.read(cx).delegate();
        rows.row(rows.selected?)
    }

    pub(crate) fn selected_path(&self, cx: &App) -> Option<ItemPath> {
        let rows = self.table.read(cx).delegate();
        rows.path(rows.selected?)
    }

    fn on_table_event(
        &mut self,
        table: Entity<TableState<Rows>>,
        event: &TableEvent,
        cx: &mut Context<'_, Self>,
    ) {
        match *event {
            TableEvent::SelectRow(row) => {
                table.update(cx, |table, _| table.delegate_mut().selected = Some(row));
                cx.notify();
            }
            TableEvent::DoubleClickedRow(row) => {
                if let Some(row) = table.read(cx).delegate().row(row) {
                    cx.emit(OpenItem(row.item));
                }
            }
            _ => {}
        }
    }

    /// Ajusta as colunas ao espaço disponível.
    fn resize(&mut self, available: Pixels, cx: &mut Context<'_, Self>) {
        if self.available == available {
            return;
        }
        self.available = available;
        self.table.update(cx, |table, cx| {
            let layout = table.delegate().layout();
            table.delegate_mut().columns = fit(layout, available, cx.design());
            table.refresh(cx);
            cx.notify();
        });
    }
}

impl Focusable for ChangeList {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.table.focus_handle(cx)
    }
}

impl Render for ChangeList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let row = cx.design().part(Part::Row);
        let this = cx.entity();
        div()
            .id("change-list")
            .key_context(LIST)
            .size_full()
            .text_size(cx.design().text(TextSize::Body))
            .on_action(cx.listener(|this, _: &EnterFolder, _, cx| {
                if let Some(row) = this.selected(cx) {
                    cx.emit(OpenItem(row.item));
                }
            }))
            .on_action(cx.listener(|this, _: &LeaveFolder, _, cx| {
                this.session.update(cx, |session, cx| session.go_up(cx));
            }))
            .on_action(cx.listener(|this, _: &CopyPath, _, cx| {
                if let Some(path) = this.selected_path(cx) {
                    copy_path(&this.session, &path, cx);
                }
            }))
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

fn is_now(compared: &Option<Arc<Compared>>) -> bool {
    compared.as_ref().is_none_or(|compared| compared.is_now())
}
