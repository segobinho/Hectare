//! Rodapé: o que está selecionado, exportar e salvar.

use super::{Comparer, page::plain_save};
use crate::{
    changes::{Shown, View},
    list::change_name,
};
use gpui_kit::{Context, Div, ParentElement as _, SharedString, Styled as _, div};
use hectare_design::{
    ActiveDesign as _, Language,
    components::{footer, footer_text},
};
use hectare_exporter::{Exporter, Format, Write};
use hectare_snapshot::{Change, Export, Row, Table, replace};
use rust_i18n::t;
use std::sync::Arc;

impl Comparer {
    /// Rodapé da tela, sem os botões da limpeza.
    pub fn footer(&self, cx: &Context<'_, Self>) -> Div {
        let bar = footer(cx).child(self.footer_text(cx));
        let Some(shown) = &self.shown else {
            return bar;
        };
        let write = writer(shown, cx.design().look.language);
        let name = SharedString::from(t!("export.file"));
        bar.child(
            div()
                .flex_shrink_0()
                .child(Exporter::button(&self.exporter, name, write, cx)),
        )
        .children(self.save_button(plain_save(cx), cx))
    }

    fn footer_text(&self, cx: &Context<'_, Self>) -> Div {
        let language = cx.design().look.language;
        let Some(shown) = &self.shown else {
            let session = self.session.read(cx);
            let is_known = session.current_tree().is_some() && self.readings(cx).is_empty();
            let hint = match session.disk() {
                _ if !is_known => String::new().into(),
                Some(_) => t!("footer.none_disk"),
                None => t!("footer.none_folder"),
            };
            return footer_text(None, hint, cx);
        };
        if let Some((path, row)) = self.selected(cx) {
            let name = String::from_utf8_lossy(path.name()).into_owned();
            let detail = if shown.wanted.view == View::Files {
                self.session.read(cx).full_path(&path).unwrap_or_default()
            } else {
                detail(shown, row, language)
            };
            return footer_text(Some(name.into()), detail, cx);
        }
        let hint = match (shown.wanted.view, shown.rows.len()) {
            (View::Folders | View::Treemap, _) => t!("footer.select"),
            (View::Files, 1) => t!("footer.files.one"),
            (View::Files, count) => {
                t!("footer.files.many", count = language.count(count as u64))
            }
        };
        footer_text(None, hint, cx)
    }
}

/// Quantas pastas novas há em uma pasta ou, sem nenhuma, os dois tamanhos.
fn detail(shown: &Shown, row: Row, language: Language) -> String {
    let item = row.item;
    let compared = &shown.compared;
    let comparison = &compared.comparison;
    if shown.wanted.view == View::Folders && compared.is_folder(item) && item.before.is_some() {
        let rows = comparison.children(item);
        let new = rows
            .iter()
            .filter(|row| row.change == Change::New && compared.is_folder(row.item));
        match new.count() {
            0 => {}
            1 => return t!("footer.new.one").into(),
            count => {
                let count = language.count(count as u64);
                return t!("footer.new.many", count = count).into();
            }
        }
    }
    let after = comparison.size_after(item);
    let before = match row.change {
        Change::Unknown => return change_name(row.change).into(),
        // O gráfico não procura na leitura antiga um arquivo que não mudou.
        Change::Same => after,
        _ => comparison.size_before(item),
    };
    let (before, after) = (language.size(before), language.size(after));
    if compared.is_now() {
        t!("footer.sizes_now", before = before, after = after).into()
    } else {
        t!("footer.sizes", before = before, after = after).into()
    }
}

/// Escreve a lista que está na tela. O gráfico vira a lista de arquivos dele.
fn writer(shown: &Shown, language: Language) -> Option<Write> {
    if shown.rows.is_empty() {
        return None;
    }
    let (compared, rows) = (shown.compared.clone(), shown.rows.clone());
    let table = table(language);
    Some(Arc::new(move |path, format| {
        let export = Export {
            comparison: &compared.comparison,
            rows: &rows,
        };
        replace(path, |output| match format {
            Format::Csv => export.write_csv(output, &table),
            Format::Json => export.write_json(output),
        })
    }))
}

fn table(language: Language) -> Table {
    Table {
        separator: language.column_separator(),
        titles: [
            t!("column.name"),
            t!("column.folder"),
            t!("column.happened"),
            t!("column.bytes_before"),
            t!("column.bytes_after"),
            t!("column.bytes_difference"),
        ]
        .map(Into::into),
        changes: [
            Change::New,
            Change::Grew,
            Change::Shrank,
            Change::Gone,
            Change::Same,
            Change::Unknown,
        ]
        .map(|change| change_name(change).to_string()),
    }
}
