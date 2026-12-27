//! Exportação de uma lista para planilha ou para outro programa, com a pergunta de
//! onde gravar e o aviso de como terminou.
//!
//! Quem tem a lista sabe escrevê-la e entrega isso pronto, em uma [`Write`].

use gpui_kit::{
    App, AppContext as _, Context, Div, Entity, IntoElement, SharedString, Task,
    assets::IconName,
    component::{
        Disableable as _, Icon,
        menu::{DropdownMenu as _, PopupMenuItem},
    },
};
use hectare_design::components::{Tone, button, notice_band};
use rust_i18n::t;
use std::{
    env, io,
    path::{Path, PathBuf},
    sync::Arc,
};

rust_i18n::i18n!("locales", fallback = "en");

/// Formato do arquivo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Planilha.
    Csv,
    /// Para outro programa ler.
    Json,
}

/// Grava a lista em um arquivo, fora da thread da tela.
pub type Write = Arc<dyn Fn(&Path, Format) -> io::Result<()> + Send + Sync>;

impl Format {
    const fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Json => "json",
        }
    }
}

/// Grava uma lista onde a pessoa escolher.
#[derive(Default)]
pub struct Exporter {
    /// Última pasta escolhida.
    folder: Option<PathBuf>,
    /// Como terminou a última exportação.
    outcome: Option<Result<PathBuf, io::ErrorKind>>,
    working: Option<Task<()>>,
}

impl Exporter {
    /// Botão com os formatos. Fica desligado se não há o que gravar. `name` é o
    /// nome sugerido para o arquivo, sem a extensão.
    pub fn button(
        this: &Entity<Self>,
        name: SharedString,
        write: Option<Write>,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let is_ready = write.is_some() && this.read(cx).working.is_none();
        let this = this.clone();
        button("export", t!("export.button"), cx)
            .icon(Icon::new(IconName::Download))
            .disabled(!is_ready)
            .dropdown_menu(move |menu, _, _| {
                let Some(write) = &write else {
                    return menu;
                };
                let formats = [
                    (Format::Csv, t!("export.csv")),
                    (Format::Json, t!("export.json")),
                ];
                formats.into_iter().fold(menu, |menu, (format, label)| {
                    let (this, name, write) = (this.clone(), name.clone(), write.clone());
                    menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                        let write = write.clone();
                        this.update(cx, |this, cx| this.start(format, &name, write, cx));
                    }))
                })
            })
    }

    /// Pergunta onde gravar e grava fora da thread da tela.
    fn start(&mut self, format: Format, name: &str, write: Write, cx: &mut Context<'_, Self>) {
        let folder = self.folder.clone().or_else(env::home_dir);
        let folder = folder.unwrap_or_default();
        let name = format!("{name}.{}", format.extension());
        let answer = cx.prompt_for_new_path(&folder, Some(&name));
        self.outcome = None;
        self.working = Some(cx.spawn(async move |this, cx| {
            let outcome = match answer.await {
                Ok(Ok(Some(path))) => {
                    let path = with_extension(path, format);
                    let save = cx.background_spawn(async move {
                        let result = write(&path, format);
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
    pub fn notice(&self, cx: &mut Context<'_, Self>) -> Option<Div> {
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

/// Completa um nome digitado sem extensão. Se já houver um arquivo com o nome
/// completo, fica como a pessoa digitou: ela não confirmou a troca dele.
fn with_extension(path: PathBuf, format: Format) -> PathBuf {
    if path.extension().is_some() {
        return path;
    }
    let complete = path.with_extension(format.extension());
    if complete.exists() { path } else { complete }
}
