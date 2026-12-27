//! Tabela em árvore.

use crate::{
    actions::{CONTEXT, Collapse, Expand},
    columns::fit,
    rows::{Request, Rows},
};
use files::Files;
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Render, Styled as _, Subscription, Task, Window,
    component::{
        ElementExt as _, Sizable as _, Size,
        table::{DataTable, TableEvent, TableState},
    },
    div,
};
use hectare_core::ItemPath;
use hectare_design::{ActiveDesign as _, Part, TextSize};
use hectare_session::{CopyPath, Deselect, EnterFolder, LeaveFolder, Session, copy_path};

mod files;

/// A tabela de arquivos. Acompanha a [`Session`] e altera a pasta atual, a
/// seleção e a ordem por meio dela.
pub(crate) struct FileTable {
    session: Entity<Session>,
    table: Entity<TableState<Files>>,
    /// Pedido que deu origem às linhas em tela.
    shown: Option<Request>,
    /// Pedido em preparo. Trocar a tarefa cancela a anterior.
    building: Option<(Request, Task<()>)>,
    available: Pixels,
    /// Última seleção que a tabela conhece. Outra veio de fora dela.
    known: Option<ItemPath>,
    /// A seleção que veio de fora ainda precisa ser mostrada.
    is_reveal_pending: bool,
    _subscriptions: [Subscription; 3],
}

impl FileTable {
    /// Cria a tabela ligada ao que está aberto, com a largura que ela vai ter.
    pub fn new(
        session: Entity<Session>,
        available: Pixels,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let table = cx.new(|cx| {
            let files = Files {
                session: session.clone(),
                rows: Rows::default(),
                columns: fit(available, cx.design()),
                selected: None,
            };
            TableState::new(files, window, cx)
                .col_movable(false)
                .col_resizable(false)
                .col_selectable(false)
                .sortable(false)
        });
        let subscriptions = [
            cx.observe(&session, |this, _, cx| this.update_rows(cx)),
            cx.subscribe(&table, Self::on_table_event),
            // Trocar o tema ou o idioma muda as larguras e os títulos.
            cx.observe_global::<hectare_design::Design>(|this, cx| {
                let available = std::mem::take(&mut this.available);
                this.resize(available, cx);
            }),
        ];
        let mut this = Self {
            session,
            table,
            shown: None,
            building: None,
            available,
            known: None,
            is_reveal_pending: false,
            _subscriptions: subscriptions,
        };
        this.update_rows(cx);
        this
    }

    /// Prepara as linhas em segundo plano se o que está aberto mudou.
    fn update_rows(&mut self, cx: &mut Context<'_, Self>) {
        let session = self.session.read(cx);
        if session.selected() != self.known.as_ref() {
            self.known = session.selected().cloned();
            self.is_reveal_pending = self.known.is_some();
        }
        let request = Request {
            content: session.content().clone(),
            folder: session.folder().clone(),
            open: session.open_folders().clone(),
            sort: session.sort(),
        };
        let latest = self.building.as_ref().map(|(request, _)| request);
        let latest = latest.or(self.shown.as_ref());
        if latest.is_some_and(|latest| latest.is_same(&request)) {
            if self.building.is_none() {
                self.show_selection(false, cx);
            }
            return;
        }
        let previous = self.table.read(cx).delegate().rows.clone();
        let work = cx.background_spawn({
            let request = request.clone();
            async move { Rows::build(&request, &previous) }
        });
        let task = cx.spawn(async move |this, cx| {
            let rows = work.await;
            // Só falha se a janela já fechou.
            let _ = this.update(cx, |this, cx| this.show_rows(rows, cx));
        });
        self.building = Some((request, task));
    }

    fn show_rows(&mut self, rows: Rows, cx: &mut Context<'_, Self>) {
        let Some((request, _)) = self.building.take() else {
            return;
        };
        // Durante a leitura os itens trocam de lugar. Seguir a seleção a cada
        // mudança tiraria da pessoa o controle da rolagem.
        let moved = self
            .shown
            .as_ref()
            .is_none_or(|shown| shown.folder != request.folder || shown.sort != request.sort);
        self.shown = Some(request);
        self.table.update(cx, |table, cx| {
            let files = table.delegate_mut();
            files.rows = rows;
            cx.notify();
        });
        self.show_selection(moved, cx);
    }

    /// Marca na tabela o item selecionado. Com `reveal`, rola até ele, ou até o
    /// começo se não houver seleção. Uma seleção que veio do gráfico só rola a
    /// tabela se a linha não estiver à vista.
    fn show_selection(&mut self, reveal: bool, cx: &mut Context<'_, Self>) {
        let selected = self.session.read(cx).selected().cloned();
        let is_outside = std::mem::take(&mut self.is_reveal_pending);
        self.table.update(cx, |table, cx| {
            let files = table.delegate();
            let still_there = files
                .selected
                .filter(|&row| selected.is_some() && files.rows.path(row) == selected);
            let row = still_there
                .or_else(|| selected.as_ref().and_then(|path| files.rows.position(path)));
            let is_hidden = |row| !table.visible_range().rows().contains(&row);
            if reveal || is_outside && row.is_some_and(is_hidden) {
                table.scroll_to_row(row.unwrap_or(0), cx);
            }
            if table.delegate().selected == row && table.selected_row() == row {
                return;
            }
            table.delegate_mut().selected = row;
            match row {
                Some(row) => table.set_selected_row(row, cx),
                None => table.clear_selection(cx),
            }
        });
    }

    fn on_table_event(
        &mut self,
        table: Entity<TableState<Files>>,
        event: &TableEvent,
        cx: &mut Context<'_, Self>,
    ) {
        match *event {
            TableEvent::SelectRow(row) => {
                let path = table.update(cx, |table, _| {
                    let files = table.delegate_mut();
                    files.selected = Some(row);
                    files.rows.path(row)
                });
                if path.is_some() {
                    self.known.clone_from(&path);
                    self.session
                        .update(cx, |session, cx| session.select(path, cx));
                }
            }
            TableEvent::DoubleClickedRow(row) => self.enter(Some(row), cx),
            _ => {}
        }
    }

    fn selected_row(&self, cx: &App) -> Option<usize> {
        self.table.read(cx).delegate().selected
    }

    fn enter(&self, row: Option<usize>, cx: &mut Context<'_, Self>) {
        let files = self.table.read(cx).delegate();
        if let Some(path) = row.and_then(|row| files.folder_at(row)) {
            self.session
                .update(cx, |session, cx| session.enter(path, cx));
        }
    }

    fn move_to(&self, row: usize, cx: &mut Context<'_, Self>) {
        self.table.update(cx, |table, cx| {
            table.set_selected_row(row, cx);
            table.scroll_to_row(row, cx);
        });
    }

    fn expand(&mut self, _: &Expand, _: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(row) = self.selected_row(cx) else {
            return;
        };
        let rows = &self.table.read(cx).delegate().rows;
        let is_open = rows.item(row).map(|item| item.is_open);
        let has_child = rows.parent(row + 1) == Some(row);
        let folder = self.table.read(cx).delegate().folder_at(row);
        match (folder, is_open) {
            (Some(_), Some(true)) if has_child => self.move_to(row + 1, cx),
            (Some(folder), Some(false)) => self
                .session
                .update(cx, |session, cx| session.set_open(folder, true, cx)),
            _ => {}
        }
    }

    fn collapse(&mut self, _: &Collapse, _: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(row) = self.selected_row(cx) else {
            return;
        };
        let rows = &self.table.read(cx).delegate().rows;
        let is_open = rows.item(row).is_some_and(|item| item.is_open);
        if is_open && let Some(folder) = rows.path(row) {
            self.session
                .update(cx, |session, cx| session.set_open(folder, false, cx));
        } else if let Some(parent) = rows.parent(row) {
            self.move_to(parent, cx);
        }
    }

    /// Ajusta as colunas ao espaço disponível.
    fn resize(&mut self, available: Pixels, cx: &mut Context<'_, Self>) {
        if self.available == available {
            return;
        }
        self.available = available;
        self.table.update(cx, |table, cx| {
            table.delegate_mut().columns = fit(available, cx.design());
            table.refresh(cx);
            cx.notify();
        });
    }
}

impl Focusable for FileTable {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.table.focus_handle(cx)
    }
}

impl Render for FileTable {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let row = cx.design().part(Part::Row);
        let this = cx.entity();
        div()
            .id("file-table")
            .key_context(CONTEXT)
            .size_full()
            .bg(cx.design().colors.panel)
            .text_size(cx.design().text(TextSize::Body))
            .on_action(cx.listener(|this, _: &EnterFolder, _, cx| {
                this.enter(this.selected_row(cx), cx);
            }))
            .on_action(cx.listener(|this, _: &LeaveFolder, _, cx| {
                this.session.update(cx, |session, cx| session.go_up(cx));
            }))
            .on_action(cx.listener(Self::expand))
            .on_action(cx.listener(Self::collapse))
            .on_action(cx.listener(|this, _: &CopyPath, _, cx| {
                let session = this.session.read(cx);
                if let Some(path) = session.selected().cloned() {
                    copy_path(&this.session, &path, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Deselect, _, cx| {
                this.session
                    .update(cx, |session, cx| session.select(None, cx));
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
