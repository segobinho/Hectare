//! Exportação dos resultados e o aviso de como ela terminou.

use crate::search::Results;
use gpui_kit::{
    App, AppContext as _, Context, Div, Entity, IntoElement, SharedString, Task,
    assets::IconName,
    component::{
        Disableable as _, Icon,
        menu::{DropdownMenu as _, PopupMenuItem},
    },
};
use hectare_analyze::{Export, Hit, Table};
use hectare_core::{FileKind, Tree};
use hectare_design::{
    ActiveDesign as _, Language,
    components::{Tone, button, notice_band},
};
use jiff::tz::TimeZone;
use rust_i18n::t;
use std::{
    env, io,
    path::{Path, PathBuf},
    sync::Arc,
};

/// Formato do arquivo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    Csv,
    Json,
}

impl Format {
    const fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Json => "json",
        }
    }
}

/// Grava os resultados onde a pessoa escolher.
#[derive(Default)]
pub(crate) struct Exporter {
    /// Última pasta escolhida.
    folder: Option<PathBuf>,
    /// Como terminou a última exportação.
    outcome: Option<Result<PathBuf, io::ErrorKind>>,
    working: Option<Task<()>>,
}

impl Exporter {
    /// Botão com os formatos. Fica desligado se não há o que exportar.
    pub(crate) fn button(
        this: &Entity<Self>,
        results: Option<&Results>,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let data = results
            .filter(|results| !results.hits.is_empty())
            .map(|results| (results.tree.clone(), results.hits.clone()));
        let is_ready = data.is_some() && this.read(cx).working.is_none();
        let this = this.clone();
        button("export", t!("export.button"), cx)
            .icon(Icon::new(IconName::Download))
            .disabled(!is_ready)
            .dropdown_menu(move |menu, _, _| {
                let Some((tree, hits)) = &data else {
                    return menu;
                };
                let formats = [
                    (Format::Csv, t!("export.csv")),
                    (Format::Json, t!("export.json")),
                ];
                formats.into_iter().fold(menu, |menu, (format, label)| {
                    let (this, tree, hits) = (this.clone(), tree.clone(), hits.clone());
                    menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                        let (tree, hits) = (tree.clone(), hits.clone());
                        this.update(cx, |this, cx| this.start(format, tree, hits, cx));
                    }))
                })
            })
    }

    /// Pergunta onde gravar e grava fora da thread da tela.
    fn start(
        &mut self,
        format: Format,
        tree: Arc<Tree>,
        hits: Arc<[Hit]>,
        cx: &mut Context<'_, Self>,
    ) {
        let folder = self.folder.clone().or_else(env::home_dir);
        let folder = folder.unwrap_or_default();
        let name = format!("{}.{}", t!("export.file"), format.extension());
        let answer = cx.prompt_for_new_path(&folder, Some(&name));
        let table = table(cx.design().look.language);
        self.outcome = None;
        self.working = Some(cx.spawn(async move |this, cx| {
            let outcome = match answer.await {
                Ok(Ok(Some(path))) => {
                    let path = with_extension(path, format);
                    let save = cx.background_spawn(async move {
                        let result = save(&path, format, &tree, &hits, &table);
                        result.map(|()| path).map_err(|error| error.kind())
                    });
                    Some(save.await)
                }
                // A pessoa desistiu, ou a janela fechou.
                Ok(Ok(None)) | Err(_) => None,
                Ok(Err(_)) => Some(Err(io::ErrorKind::Other)),
            };
            // Só falha se a janela já fechou.
            let _ = this.update(cx, |this, cx| {
                this.working = None;
                if let Some(Ok(path)) = &outcome {
                    this.folder = path.parent().map(Path::to_owned);
                }
                this.outcome = outcome;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Diz como terminou a última exportação.
    pub(crate) fn notice(&self, cx: &mut Context<'_, Self>) -> Option<Div> {
        let outcome = self.outcome.as_ref()?;
        let close = button("close-export", t!("export.close"), cx).on_click(cx.listener(
            |this, _, _, cx| {
                this.outcome = None;
                cx.notify();
            },
        ));
        let (tone, icon, title, detail): (_, _, _, SharedString) = match outcome {
            Ok(path) => (
                Tone::Neutral,
                IconName::Info,
                t!("export.saved"),
                path.display().to_string().into(),
            ),
            Err(kind) => {
                let reason = match kind {
                    io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
                        t!("export.denied")
                    }
                    io::ErrorKind::StorageFull => t!("export.full"),
                    _ => t!("export.other"),
                };
                let title = t!("export.failed");
                (Tone::Danger, IconName::TriangleAlert, title, reason.into())
            }
        };
        Some(notice_band(tone, icon, title, detail, close, cx))
    }
}

fn save(path: &Path, format: Format, tree: &Tree, hits: &[Hit], table: &Table) -> io::Result<()> {
    let export = Export { tree, hits };
    export.save(path, |export, output| match format {
        Format::Csv => export.write_csv(output, table, &TimeZone::system()),
        Format::Json => export.write_json(output),
    })
}

/// Completa um nome digitado sem extensão. Se já houver um arquivo com o nome
/// completo, fica como a pessoa digitou: ela não confirmou a troca dele.
fn with_extension(path: PathBuf, format: Format) -> PathBuf {
    if path.extension().is_some() {
        return path;
    }
    let complete = path.with_extension(format.extension());
    if complete.exists() { path } else { complete }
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
