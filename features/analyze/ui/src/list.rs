//! Lista de arquivos, do maior para o menor, igual na busca e nos maiores.

use crate::actions::{CopyPath, LIST, ShowSelected};
use columns::fit;
use files::Files;
use gpui_kit::{
    App, AppContext as _, ClipboardItem, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, Styled as _,
    Subscription, Window,
    component::{
        ElementExt as _, Sizable as _, Size,
        table::{DataTable, TableEvent, TableState},
    },
    div,
};
use hectare_analyze::Hit;
use hectare_core::{ItemPath, Tree};
use hectare_design::{ActiveDesign as _, Design, Part, TextSize};
use hectare_session::Session;
use std::sync::Arc;

pub(crate) use columns::Layout;

mod columns;
mod files;

/// A pessoa quer ver este arquivo na tela Explorar.
#[derive(Clone, Debug)]
pub(crate) struct OpenFile(pub ItemPath);

/// A lista. Só as linhas à vista viram texto.
pub(crate) struct FileList {
    session: Entity<Session>,
    table: Entity<TableState<Files>>,
    layout: Layout,
    available: Pixels,
    /// Seleção de antes de [`Self::release`].
    kept: Option<ItemPath>,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<OpenFile> for FileList {}

impl FileList {
    pub(crate) fn new(
        session: Entity<Session>,
        layout: Layout,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let available = window.viewport_size().width;
        let this = cx.weak_entity();
        let table = cx.new(|cx| {
            let columns = fit(layout, available, cx.design());
            let files = Files::new(session.clone(), this, columns);
            TableState::new(files, window, cx)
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
            // O caminho mostrado vem do lugar aberto.
            cx.observe(&session, |_, _, cx| cx.notify()),
        ];
        Self {
            session,
            table,
            layout,
            available,
            kept: None,
            _subscriptions: subscriptions,
        }
    }

    /// Troca os arquivos e volta ao começo, sem seleção.
    pub(crate) fn show(
        &mut self,
        tree: Option<Arc<Tree>>,
        hits: Arc<[Hit]>,
        cx: &mut Context<'_, Self>,
    ) {
        self.kept = None;
        self.table.update(cx, |table, cx| {
            table.delegate_mut().show(tree, hits);
            table.clear_selection(cx);
            table.scroll_to_row(0, cx);
            cx.notify();
        });
        cx.notify();
    }

    /// Troca os arquivos porque o disco mudou. A seleção e a rolagem ficam.
    pub(crate) fn update(&mut self, tree: Arc<Tree>, hits: Arc<[Hit]>, cx: &mut Context<'_, Self>) {
        let selected = self.kept.take().or_else(|| self.selected(cx));
        let row = selected
            .and_then(|path| tree.find(&path))
            .and_then(|id| hits.iter().position(|hit| hit.id == id));
        self.table.update(cx, |table, cx| {
            table.delegate_mut().show(Some(tree), hits);
            match row {
                Some(row) => {
                    table.delegate_mut().selected = Some(row);
                    table.set_selected_row(row, cx);
                }
                None => table.clear_selection(cx),
            }
            cx.notify();
        });
        cx.notify();
    }

    /// Solta a árvore e os arquivos. A seleção volta com [`Self::update`].
    pub(crate) fn release(&mut self, cx: &mut Context<'_, Self>) {
        self.kept = self.kept.take().or_else(|| self.selected(cx));
        self.table.update(cx, |table, _| {
            table.delegate_mut().show(None, Arc::default());
        });
    }

    /// Endereço do arquivo selecionado.
    pub(crate) fn selected(&self, cx: &App) -> Option<ItemPath> {
        let files = self.table.read(cx).delegate();
        files.path(files.selected?)
    }

    /// Leva o teclado para a lista, com uma linha selecionada.
    pub(crate) fn focus_first(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.table.update(cx, |table, cx| {
            let files = table.delegate();
            if files.selected.is_none() && !files.is_empty() {
                table.set_selected_row(0, cx);
            }
        });
        window.focus(&self.focus_handle(cx), cx);
    }

    fn on_table_event(
        &mut self,
        table: Entity<TableState<Files>>,
        event: &TableEvent,
        cx: &mut Context<'_, Self>,
    ) {
        match *event {
            TableEvent::SelectRow(row) => {
                table.update(cx, |table, _| table.delegate_mut().selected = Some(row));
                cx.notify();
            }
            TableEvent::DoubleClickedRow(row) => {
                let path = table.read(cx).delegate().path(row);
                self.open(path, cx);
            }
            _ => {}
        }
    }

    fn open(&self, path: Option<ItemPath>, cx: &mut Context<'_, Self>) {
        if let Some(path) = path {
            cx.emit(OpenFile(path));
        }
    }

    fn copy(&self, path: &ItemPath, cx: &mut Context<'_, Self>) {
        if let Some(path) = self.session.read(cx).full_path(path) {
            cx.write_to_clipboard(ClipboardItem::new_string(path));
        }
    }

    /// Ajusta as colunas ao espaço disponível.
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

impl Focusable for FileList {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.table.focus_handle(cx)
    }
}

impl Render for FileList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let row = cx.design().part(Part::Row);
        let this = cx.entity();
        div()
            .id("file-list")
            .key_context(LIST)
            .size_full()
            .bg(cx.design().colors.panel)
            .text_size(cx.design().text(TextSize::Body))
            .on_action(cx.listener(|this, _: &ShowSelected, _, cx| {
                this.open(this.selected(cx), cx);
            }))
            .on_action(cx.listener(|this, _: &CopyPath, _, cx| {
                if let Some(path) = this.selected(cx) {
                    this.copy(&path, cx);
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
