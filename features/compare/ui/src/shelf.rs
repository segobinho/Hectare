//! As leituras salvas neste computador.

use gpui_kit::{
    App, AppContext as _, Context, Div, EventEmitter, PathPromptOptions, SharedString, Task,
    assets::IconName,
};
use hectare_core::{ByteSize, Timestamp, Tree};
use hectare_design::{
    ActiveDesign as _,
    components::{Tone, button, notice_band},
};
use hectare_session::Session;
use hectare_snapshot::{Details, Library, ReadError, Saved, VolumeInfo, read};
use jiff::tz::TimeZone;
use rust_i18n::t;
use std::{
    fs::File,
    io::{self, BufReader},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, atomic::AtomicBool},
};

/// O que só outras partes do programa sabem.
#[derive(Clone)]
pub struct Links {
    /// Onde as leituras ficam. Sem ela, só dá para abrir arquivos.
    pub library: Option<Library>,
    /// Número do disco em que um caminho está. É chamada fora da thread da tela.
    pub volume: fn(&Path) -> Option<u64>,
    /// Nome de um lugar, como "Disco C:".
    pub name: fn(&Path) -> SharedString,
    /// Data do que está aberto.
    pub date: Rc<dyn Fn(&App) -> Timestamp>,
}

impl Links {
    /// Uma leitura para salvar ou comparar.
    pub(crate) fn current(&self, session: &Session, cx: &App) -> Option<Current> {
        let tree = session.current_tree()?.clone();
        Some(Current {
            tree,
            path: session.place()?.path.clone(),
            taken: (self.date)(cx),
            space: session.disk().map(|disk| (disk.total, disk.free)),
            volume: self.volume,
        })
    }
}

/// O que está aberto agora, pronto para ir para outra thread.
#[derive(Clone)]
pub(crate) struct Current {
    pub tree: Arc<Tree>,
    path: PathBuf,
    taken: Timestamp,
    space: Option<(ByteSize, ByteSize)>,
    volume: fn(&Path) -> Option<u64>,
}

impl Current {
    /// Pergunta ao sistema qual é o disco.
    pub(crate) fn details(&self) -> Details {
        Details {
            taken: self.taken,
            volume: VolumeInfo {
                id: (self.volume)(&self.path),
                space: self.space,
            },
        }
    }
}

/// O que aconteceu com os arquivos.
#[derive(Clone, Debug)]
pub enum ShelfEvent {
    /// Uma leitura foi aberta para ser vista nas telas do programa.
    Opened {
        /// O arquivo e o resumo dela.
        saved: Saved,
        /// O conteúdo.
        tree: Arc<Tree>,
    },
}

enum Notice {
    Saved(ByteSize),
    /// O que não deu certo e por quê.
    Failed(SharedString, SharedString),
}

/// As leituras salvas, e o que dá para fazer com elas.
pub struct Shelf {
    links: Links,
    saved: Vec<Saved>,
    /// Gravando, abrindo ou excluindo. Um de cada vez.
    working: Option<Task<()>>,
    listing: Option<Task<()>>,
    notice: Option<Notice>,
}

impl EventEmitter<ShelfEvent> for Shelf {}

impl Shelf {
    /// Abre a pasta das leituras salvas.
    pub fn new(links: Links, cx: &mut Context<'_, Self>) -> Self {
        let mut this = Self {
            links,
            saved: Vec::new(),
            working: None,
            listing: None,
            notice: None,
        };
        this.refresh(cx);
        this
    }

    pub(crate) const fn links(&self) -> &Links {
        &self.links
    }

    /// Da mais nova para a mais antiga.
    pub(crate) fn saved(&self) -> &[Saved] {
        &self.saved
    }

    pub(crate) const fn is_busy(&self) -> bool {
        self.working.is_some()
    }

    pub(crate) fn can_save(&self) -> bool {
        self.links.library.is_some() && !self.is_busy()
    }

    /// A pasta, se já houver algo nela.
    pub(crate) fn folder(&self) -> Option<&Path> {
        let library = self.links.library.as_ref()?;
        (!self.saved.is_empty()).then(|| library.folder())
    }

    pub(crate) fn name_of(&self, saved: &Saved) -> SharedString {
        (self.links.name)(&saved.info.path())
    }

    /// Procura as leituras salvas de novo. Outro programa, como o `hectare save`,
    /// também grava na pasta.
    pub fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        let Some(library) = self.links.library.clone() else {
            return;
        };
        // Sem conseguir listar, a tela mostra que não há nenhuma.
        let list = cx.background_spawn(async move { library.list().unwrap_or_default() });
        self.listing = Some(cx.spawn(async move |this, cx| {
            let saved = list.await;
            // Só falha se a janela já fechou.
            let _ = this.update(cx, |this, cx| {
                this.listing = None;
                if this.saved != saved {
                    this.saved = saved;
                    cx.notify();
                }
            });
        }));
    }

    /// Salva o que está aberto, se foi lido até o fim.
    pub(crate) fn save(&mut self, current: Option<Current>, cx: &mut Context<'_, Self>) {
        let (Some(library), Some(current)) = (self.links.library.clone(), current) else {
            return;
        };
        self.start(
            move || library.add(&current.tree, current.details(), &TimeZone::system()),
            |this, result, cx| match result {
                Ok(saved) => {
                    this.notice = Some(Notice::Saved(ByteSize::new(saved.bytes)));
                    this.saved.insert(0, saved);
                    this.refresh(cx);
                }
                Err(error) => this.fail(t!("shelf.save_failed"), io_text(error.kind())),
            },
            cx,
        );
    }

    /// Exclui uma leitura salva. Os arquivos do disco não mudam.
    pub(crate) fn remove(&mut self, path: PathBuf, cx: &mut Context<'_, Self>) {
        let Some(library) = self.links.library.clone() else {
            return;
        };
        self.start(
            move || library.remove(&path).map(|()| path),
            |this, result, cx| {
                match result {
                    Ok(path) => this.saved.retain(|saved| saved.path != path),
                    Err(error) => this.fail(t!("shelf.remove_failed"), io_text(error.kind())),
                }
                this.refresh(cx);
            },
            cx,
        );
    }

    /// Abre uma leitura para ser vista nas telas do programa.
    pub(crate) fn open(&mut self, path: PathBuf, cx: &mut Context<'_, Self>) {
        self.start(
            move || load(path, &AtomicBool::new(false)),
            |this, result, cx| match result {
                Ok((saved, tree)) => cx.emit(ShelfEvent::Opened { saved, tree }),
                Err(error) => this.fail_to_read(&error),
            },
            cx,
        );
    }

    /// Pergunta qual arquivo abrir e o entrega a `chosen`.
    pub(crate) fn choose_file(
        &mut self,
        chosen: impl FnOnce(&mut Self, PathBuf, &mut Context<'_, Self>) + 'static,
        cx: &mut Context<'_, Self>,
    ) {
        if self.is_busy() {
            return;
        }
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t!("shelf.choose").into()),
        });
        self.notice = None;
        self.working = Some(cx.spawn(async move |this, cx| {
            let path = match answer.await {
                Ok(Ok(paths)) => paths.and_then(|mut paths| paths.pop()),
                // Sem a janela do sistema, não há o que escolher.
                Ok(Err(_)) | Err(_) => None,
            };
            let _ = this.update(cx, |this, cx| {
                this.working = None;
                if let Some(path) = path {
                    chosen(this, path, cx);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn fail(&mut self, title: impl Into<SharedString>, reason: SharedString) {
        self.notice = Some(Notice::Failed(title.into(), reason));
    }

    pub(crate) fn fail_to_read(&mut self, error: &ReadError) {
        self.fail(t!("shelf.open_failed"), read_text(error));
    }

    /// O arquivo escolhido é de outra pasta, e não há o que comparar.
    pub(crate) fn refuse(&mut self, saved: &Saved) {
        let reason = t!("shelf.other_place", name = self.name_of(saved));
        self.fail(t!("shelf.no_compare"), reason.into());
    }

    /// Faz algo fora da thread da tela, se não houver outra coisa em andamento.
    pub(crate) fn start<Output: Send + 'static>(
        &mut self,
        work: impl FnOnce() -> Output + Send + 'static,
        done: impl FnOnce(&mut Self, Output, &mut Context<'_, Self>) + 'static,
        cx: &mut Context<'_, Self>,
    ) {
        if self.is_busy() {
            return;
        }
        self.notice = None;
        let work = cx.background_spawn(async move { work() });
        self.working = Some(cx.spawn(async move |this, cx| {
            let output = work.await;
            let _ = this.update(cx, |this, cx| {
                this.working = None;
                done(this, output, cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Diz como terminou o último pedido.
    pub(crate) fn notice(&self, cx: &mut Context<'_, Self>) -> Option<Div> {
        let notice = self.notice.as_ref()?;
        let close =
            button("close-shelf", t!("shelf.close"), cx).on_click(cx.listener(|this, _, _, cx| {
                this.notice = None;
                cx.notify();
            }));
        Some(match notice {
            Notice::Saved(size) => {
                let size = cx.design().look.language.size(*size);
                let (title, detail) = (t!("shelf.saved"), t!("shelf.saved_detail", size = size));
                notice_band(Tone::Success, IconName::Check, title, detail, close, cx)
            }
            Notice::Failed(title, reason) => {
                let (title, reason) = (title.clone(), reason.clone());
                notice_band(
                    Tone::Danger,
                    IconName::TriangleAlert,
                    title,
                    reason,
                    close,
                    cx,
                )
            }
        })
    }
}

/// Lê um arquivo inteiro.
pub(crate) fn load(path: PathBuf, cancel: &AtomicBool) -> Result<(Saved, Arc<Tree>), ReadError> {
    let file = File::open(&path).map_err(ReadError::Io)?;
    let bytes = file.metadata().map_err(ReadError::Io)?.len();
    let (info, tree) = read(&mut BufReader::new(file), cancel)?;
    Ok((Saved { path, bytes, info }, Arc::new(tree)))
}

/// Por que um arquivo não abriu.
pub(crate) fn read_text(error: &ReadError) -> SharedString {
    match error {
        ReadError::NotASnapshot => t!("read.not_ours").into(),
        ReadError::Newer => t!("read.newer").into(),
        ReadError::Damaged => t!("read.damaged").into(),
        ReadError::Cancelled => t!("read.other").into(),
        ReadError::Io(error) => io_text(error.kind()),
    }
}

fn io_text(kind: io::ErrorKind) -> SharedString {
    match kind {
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => t!("read.denied"),
        io::ErrorKind::StorageFull => t!("read.full"),
        io::ErrorKind::NotFound => t!("read.missing"),
        _ => t!("read.other"),
    }
    .into()
}
