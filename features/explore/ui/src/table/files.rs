//! Conteúdo da tabela: o texto e o desenho de cada célula.

use crate::{
    actions::{CopyPath, EnterFolder},
    columns::FileColumn,
    rows::{ItemView, RowContent, Rows},
};
use gpui_kit::{
    AnyElement, App, ClipboardItem, Context, Div, Edges, Entity, FontWeight,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Pixels, SharedString,
    Stateful, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
    assets::IconName,
    component::{
        Icon, Size,
        button::{Button, ButtonVariants as _},
        h_flex,
        menu::{PopupMenu, PopupMenuItem},
        table::{Column, TableDelegate, TableState},
        tooltip::Tooltip,
    },
    div,
    prelude::FluentBuilder as _,
};
use hectare_core::{ByteSize, Direction, ItemPath};
use hectare_design::{
    ActiveDesign as _, Part, Space,
    components::{empty_state, meter},
};
use hectare_session::Session;
use rust_i18n::t;

pub(super) fn copy_path(session: &Entity<Session>, path: &ItemPath, cx: &mut App) {
    if let Some(path) = session.read(cx).full_path(path) {
        cx.write_to_clipboard(ClipboardItem::new_string(path));
    }
}

/// O que a tabela pronta precisa saber para desenhar.
pub(super) struct Files {
    pub(super) session: Entity<Session>,
    pub(super) rows: Rows,
    pub(super) columns: Vec<(FileColumn, Pixels)>,
    pub(super) selected: Option<usize>,
    pub(super) is_live: bool,
}

impl Rows {
    pub(super) fn item(&self, row: usize) -> Option<ItemView<'_>> {
        match self.get(row)?.content {
            RowContent::Item(item) => Some(item),
            RowContent::Hidden(_) => None,
        }
    }
}

impl Files {
    /// Endereço da pasta de uma linha. Um arquivo ou uma pasta ignorada não
    /// podem ser abertos.
    pub(super) fn folder_at(&self, row: usize) -> Option<ItemPath> {
        let item = self.rows.item(row)?;
        (item.is_folder && !item.is_ignored)
            .then(|| self.rows.path(row))
            .flatten()
    }

    /// Texto de uma célula, também lido em voz alta por leitores de tela.
    fn text(&self, row: usize, column: usize, cx: &App) -> Option<SharedString> {
        let (column, _) = self.columns.get(column)?;
        let language = cx.design().look.language;
        let item = match self.rows.get(row)?.content {
            RowContent::Item(item) => item,
            RowContent::Hidden(count) => {
                return (*column == FileColumn::Name).then(|| match count {
                    1 => t!("row.hidden.one").into(),
                    _ => t!("row.hidden.many", count = language.count(count as u64)).into(),
                });
            }
        };
        Some(match column {
            FileColumn::Name => {
                let name = String::from_utf8_lossy(item.name);
                if item.is_ignored {
                    t!("row.ignored", name = name).into()
                } else {
                    name.into_owned().into()
                }
            }
            FileColumn::Bar => return None,
            // Um zero diria que a pasta está vazia.
            FileColumn::Size | FileColumn::Share | FileColumn::Items if item.is_ignored => {
                SharedString::default()
            }
            FileColumn::Size => language.size(item.disk).into(),
            FileColumn::Share => language.percent(item.disk, self.rows.total).into(),
            FileColumn::Items if item.is_folder => language.count(item.items).into(),
            FileColumn::Items => return None,
            FileColumn::Modified => language.date(item.modified?).into(),
        })
    }

    fn name_cell(&self, row: usize, text: SharedString, cx: &App) -> AnyElement {
        let design = cx.design();
        let depth = self.rows.get(row).map_or(0, |row| row.depth);
        // Um nível muito fundo não pode empurrar o nome para fora da coluna.
        let depth = f32::from(depth.min(MAX_INDENT));
        let folder = self.folder_at(row);
        let is_open = self.rows.item(row).is_some_and(|item| item.is_open);
        let session = self.session.clone();
        let arrow = div()
            .id(("arrow", row))
            .flex()
            .flex_shrink_0()
            .items_center()
            .h_full()
            .w(design.part(Part::Indent))
            .when_some(folder, |this, folder| {
                this.child(if is_open { "▾" } else { "▸" })
                    // Abrir não muda a seleção.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        session.update(cx, |session, cx| {
                            session.set_open(folder.clone(), !is_open, cx);
                        });
                    })
            })
            .test_support();
        h_flex()
            .size_full()
            .pl(design.part(Part::Indent) * depth)
            .child(arrow)
            .child(
                div()
                    .id(("name", row))
                    .min_w_0()
                    .truncate()
                    .tooltip({
                        let text = text.clone();
                        move |window, cx| Tooltip::new(text.clone()).build(window, cx)
                    })
                    .child(text),
            )
            .into_any_element()
    }

    /// Espaço em volta do conteúdo. As pontas ficam alinhadas com a barra do
    /// topo e o rodapé.
    fn paddings(&self, column: usize, cx: &App) -> Edges<Pixels> {
        let design = cx.design();
        // Abaixo do valor da tabela pronta, o título sairia do alinhamento.
        let least = Size::Size(design.part(Part::Row))
            .table_cell_padding()
            .right;
        let inner = design.space(Space::Small).max(least);
        let outer = design.space(Space::Medium).max(least);
        let is_last = column + 1 == self.columns.len();
        Edges {
            left: if column == 0 { outer } else { Pixels::ZERO },
            right: if is_last { outer } else { inner },
            ..Edges::default()
        }
    }

    fn bar_cell(&self, row: usize, cx: &App) -> AnyElement {
        let Some(item) = self.rows.item(row) else {
            return div().into_any_element();
        };
        let colors = cx.design().colors;
        let (track, fill) = if self.selected == Some(row) {
            (colors.selection_text.opacity(0.25), colors.selection_text)
        } else {
            (colors.divider, colors.fill)
        };
        h_flex()
            .size_full()
            .child(meter(
                fraction(item.disk, self.rows.largest),
                track,
                fill,
                cx,
            ))
            .into_any_element()
    }
}

const MAX_INDENT: u16 = 12;

fn fraction(part: ByteSize, total: ByteSize) -> f32 {
    if total == ByteSize::ZERO {
        return 0.;
    }
    // A barra tem poucas dezenas de pixels: a perda de exatidão não aparece.
    (part.bytes() as f64 / total.bytes() as f64) as f32
}

impl TableDelegate for Files {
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
            .paddings(self.paddings(index, cx));
        match column {
            FileColumn::Name | FileColumn::Bar => base,
            _ => base.text_right(),
        }
    }

    fn render_th(
        &mut self,
        index: usize,
        _: &mut Window,
        cx: &mut Context<'_, TableState<Self>>,
    ) -> impl IntoElement {
        let (column, _) = self.columns[index];
        let muted = cx.design().colors.muted;
        let cell = h_flex()
            .size_full()
            .when(column != FileColumn::Name, |this| this.justify_end())
            .text_color(muted);
        let Some(key) = column.sort_key() else {
            return cell.child(column.title());
        };
        let sort = self.session.read(cx).sort();
        let mark = (sort.key == key).then_some(match sort.direction {
            Direction::Ascending => "▴",
            Direction::Descending => "▾",
        });
        let session = self.session.clone();
        cell.child(
            Button::new(SharedString::from(format!("sort-{column:?}")))
                .text()
                .label(column.title())
                .text_color(muted)
                .font_weight(FontWeight::NORMAL)
                .children(mark)
                .on_click(move |_, _, cx| {
                    session.update(cx, |session, cx| session.sort_by(key, cx));
                }),
        )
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
            FileColumn::Bar => self.bar_cell(row, cx),
            _ => h_flex()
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
        _: &mut Context<'_, TableState<Self>>,
    ) -> PopupMenu {
        let Some(path) = self.rows.path(row) else {
            return menu;
        };
        let session = self.session.clone();
        menu.when_some(self.folder_at(row), |menu, folder| {
            let session = session.clone();
            menu.item(
                PopupMenuItem::new(t!("menu.enter"))
                    .icon(Icon::new(IconName::FolderOpen))
                    .action(Box::new(EnterFolder))
                    .on_click(move |_, _, cx| {
                        session.update(cx, |session, cx| session.enter(folder.clone(), cx));
                    }),
            )
        })
        .item(
            PopupMenuItem::new(t!("menu.copy_path"))
                .icon(Icon::new(IconName::Copy))
                .action(Box::new(CopyPath))
                .on_click(move |_, _, cx| copy_path(&session, &path, cx)),
        )
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<'_, TableState<Self>>,
    ) -> impl IntoElement {
        if self.is_live {
            empty_state(
                IconName::HardDrive,
                t!("waiting.title"),
                t!("waiting.detail"),
                cx,
            )
        } else {
            empty_state(
                IconName::FolderOpen,
                t!("empty.title"),
                t!("empty.detail"),
                cx,
            )
        }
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
