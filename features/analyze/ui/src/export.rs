//! O que a exportação grava.

use crate::search::Results;
use hectare_analyze::{Export, Table};
use hectare_core::FileKind;
use hectare_design::Language;
use hectare_exporter::{Format, Write};
use jiff::tz::TimeZone;
use rust_i18n::t;
use std::sync::Arc;

/// Escreve os resultados, se houver algum.
pub(crate) fn writer(results: Option<&Results>, language: Language) -> Option<Write> {
    let results = results.filter(|results| !results.hits.is_empty())?;
    let (tree, hits) = (results.tree.clone(), results.hits.clone());
    let table = table(language);
    Some(Arc::new(move |path, format| {
        let export = Export {
            tree: &tree,
            hits: &hits,
        };
        export.save(path, |export, output| match format {
            Format::Csv => export.write_csv(output, &table, &TimeZone::system()),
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
            t!("column.bytes"),
            t!("column.modified"),
            t!("column.kind"),
        ]
        .map(Into::into),
        kinds: FileKind::ALL.map(|kind| language.kind(kind).to_owned()),
    }
}
