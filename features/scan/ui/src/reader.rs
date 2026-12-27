//! Faz a leitura em segundo plano e guarda o que se sabe dela.

use crate::{
    disks::{Disks, place_name},
    preferences::ReadingPreferences,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, PathPromptOptions, SharedString,
    Subscription, Task,
};
use hectare_core::{ByteSize, Preview, Timestamp};
use hectare_design::Design;
use hectare_scan::{
    Control, FallbackReason, Issues, Options, Progress, Scan, ScanError, UsedEngine, Watch, scan,
    volumes,
};
use hectare_session::{Content, Place, Reading, Session};
use live::Live;
use std::{
    io,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

mod live;
mod saved;
#[cfg(test)]
mod tests;

pub use live::Following;

/// Intervalo entre duas atualizações da tela durante a leitura.
const REFRESH: Duration = Duration::from_millis(100);

/// Quanto a tela espera por uma leitura cancelada.
const PATIENCE: Duration = Duration::from_millis(100);

/// O que aconteceu com a leitura.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReaderEvent {
    /// Uma leitura começou, ou uma salva foi aberta.
    Started,
    /// As escolhas ou os lugares recentes mudaram.
    PreferencesChanged,
}

/// Lê discos e pastas e entrega o resultado à [`Session`].
///
/// Só há uma leitura por vez. Começar outra, ou soltar esta entidade, cancela a
/// que estiver em andamento.
pub struct Reader {
    session: Entity<Session>,
    preferences: ReadingPreferences,
    disks: Disks,
    run: Option<Run>,
    outcome: Option<Outcome>,
    failure: Option<Failure>,
    live: Live,
    /// Quando terminou a leitura que está na tela.
    read_at: Option<Timestamp>,
    /// A pessoa fechou o aviso desta leitura.
    is_notice_closed: bool,
    disks_task: Task<()>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<ReaderEvent> for Reader {}

/// Uma leitura em andamento.
struct Run {
    control: Arc<Control>,
    reading: Reading,
    progress: Progress,
    /// O Windows ainda está perguntando pela permissão.
    is_waiting: bool,
    /// Foi cancelada, mas ainda espera uma resposta do disco. Para a tela, acabou.
    is_stopping: bool,
    expected: Option<ByteSize>,
    shown: Option<Arc<Preview>>,
    _work: Task<()>,
    _refresh: Task<()>,
}

impl Drop for Run {
    fn drop(&mut self) {
        self.control.cancel();
    }
}

/// O que a faixa de andamento mostra.
pub(crate) struct ShownProgress<'a> {
    /// O que está sendo lido.
    pub name: SharedString,
    pub progress: &'a Progress,
    /// Total esperado, se der para saber.
    pub expected: Option<ByteSize>,
}

/// O que se sabe de uma leitura que terminou.
#[derive(Clone, Debug)]
pub(crate) struct Outcome {
    pub issues: Arc<Issues>,
    pub is_cancelled: bool,
    pub engine: UsedEngine,
    pub fallback: Option<FallbackReason>,
}

/// Um lugar que não pôde ser lido.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Failure {
    pub path: PathBuf,
    pub reason: FailureReason,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FailureReason {
    Missing,
    Denied,
    NotFolder,
    TooManyItems,
    Other,
}

impl Reader {
    /// Prepara a leitura e procura os discos.
    pub fn new(
        session: Entity<Session>,
        preferences: ReadingPreferences,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let subscriptions = [
            // Uma pasta aberta durante a leitura aparece no próximo retrato.
            cx.observe(&session, |this, _, cx| {
                this.follow(cx);
                this.watch_shown(cx);
            }),
            cx.observe_global::<Design>(|this, cx| this.translate_place(cx)),
        ];
        let mut this = Self {
            session,
            preferences,
            disks: Disks::default(),
            run: None,
            outcome: None,
            failure: None,
            live: Live::default(),
            read_at: None,
            is_notice_closed: false,
            disks_task: Task::ready(()),
            _subscriptions: subscriptions,
        };
        this.refresh_disks(cx);
        this
    }

    /// Procura os discos de novo. Um disco de rede desligado pode demorar, e a
    /// lista antiga fica até lá.
    pub fn refresh_disks(&mut self, cx: &mut Context<'_, Self>) {
        let work = cx.background_spawn(async { volumes() });
        self.disks_task = cx.spawn(async move |this, cx| {
            let found = work.await;
            // Só falha se a janela já fechou.
            let _ = this.update(cx, |this, cx| {
                this.disks = match found {
                    Ok(volumes) => Disks::Ready(volumes),
                    Err(_) => Disks::Failed,
                };
                this.update_space(cx);
                cx.notify();
            });
        });
    }

    /// Passa à sessão o espaço do disco aberto.
    fn update_space(&self, cx: &mut Context<'_, Self>) {
        // Sem a lista nova, vale o que já se sabia.
        let Disks::Ready(_) = self.disks else {
            return;
        };
        self.session.update(cx, |session, cx| {
            // Uma leitura salva traz o espaço da data dela.
            if session.taken().is_none() {
                let space = session.place();
                let space = space.and_then(|place| self.disks.space(&place.path));
                session.set_disk(space, cx);
            }
        });
    }

    /// Lê um disco ou uma pasta.
    pub fn read(&mut self, path: PathBuf, cx: &mut Context<'_, Self>) {
        let place = Place {
            name: place_name(&path),
            path: path.clone(),
        };
        let reading = self.session.update(cx, |session, cx| {
            let is_other = session.place().is_none_or(|open| open.path != path);
            if is_other || session.taken().is_some() {
                self.outcome = None;
            }
            session.start(place, cx)
        });
        self.failure = None;
        self.is_notice_closed = false;
        self.live = Live::default();

        let control = Arc::new(Control::new());
        let options = Options {
            elevate: self.preferences.fast_read,
            ignored: self.preferences.ignored.clone(),
            updatable: true,
            ..Options::default()
        };
        self.live.ignored.clone_from(&options.ignored);
        let follow = self.preferences.follow;
        let work = cx.background_spawn({
            let (control, path) = (control.clone(), path.clone());
            async move {
                // Começa antes, para que nada do que mudar no meio se perca.
                let watch = follow.then(|| Watch::new(&path).ok()).flatten();
                (scan(&path, &options, &control), watch)
            }
        });
        let work = cx.spawn(async move |this, cx| {
            let (result, watch) = work.await;
            let _ = this.update(cx, |this, cx| {
                let is_whole = result.as_ref().is_ok_and(|scan| !scan.cancelled);
                this.finish(&path, result, cx);
                if is_whole && let Some(watch) = watch {
                    this.start_following(watch, cx);
                }
            });
        });
        let refresh = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(REFRESH).await;
                if this.update(cx, Self::refresh).is_err() {
                    break;
                }
            }
        });
        self.update_space(cx);
        let expected = self.session.read(cx).place();
        let expected = expected.and_then(|place| self.disks.used(&place.path));
        // Trocar a leitura cancela a anterior.
        self.run = Some(Run {
            control,
            reading,
            progress: Progress::default(),
            is_waiting: false,
            is_stopping: false,
            expected,
            shown: None,
            _work: work,
            _refresh: refresh,
        });
        self.follow(cx);
        cx.emit(ReaderEvent::Started);
        cx.notify();
    }

    /// Lê de novo o que está aberto.
    pub fn read_again(&mut self, cx: &mut Context<'_, Self>) {
        let failed = self.failure.as_ref().map(|failure| failure.path.clone());
        let open = self
            .session
            .read(cx)
            .place()
            .map(|place| place.path.clone());
        if let Some(path) = failed.or(open) {
            self.read(path, cx);
        }
    }

    /// Para a leitura. O que já foi lido fica na tela.
    pub fn cancel(&mut self, cx: &mut Context<'_, Self>) {
        let Some(run) = &self.run else {
            return;
        };
        run.control.cancel();
        let reading = run.reading;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PATIENCE).await;
            let _ = this.update(cx, |this, cx| this.stop_waiting(reading, cx));
        })
        .detach();
        cx.notify();
    }

    /// Dá a leitura cancelada por encerrada, mesmo que um disco lento ainda não
    /// tenha respondido. O resultado entra na tela quando chegar.
    fn stop_waiting(&mut self, reading: Reading, cx: &mut Context<'_, Self>) {
        if let Some(run) = &mut self.run
            && run.reading == reading
        {
            run.is_stopping = true;
            cx.notify();
        }
    }

    /// Leitura que a tela mostra como em andamento.
    fn active(&self) -> Option<&Run> {
        self.run.as_ref().filter(|run| !run.is_stopping)
    }

    /// Pergunta por uma pasta, na janela do sistema, e a lê.
    pub fn choose_folder(&mut self, cx: &mut Context<'_, Self>) {
        self.ask_for_folder(cx, Self::read);
    }

    /// Pergunta por uma pasta que não deve ser lida.
    pub(crate) fn choose_ignored(&mut self, cx: &mut Context<'_, Self>) {
        self.ask_for_folder(cx, |this, path, cx| {
            this.change_preferences(cx, |preferences| {
                if !preferences.ignored.contains(&path) {
                    preferences.ignored.push(path);
                }
            });
        });
    }

    fn ask_for_folder(
        &mut self,
        cx: &mut Context<'_, Self>,
        then: impl FnOnce(&mut Self, PathBuf, &mut Context<'_, Self>) + 'static,
    ) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            // Sem resposta, a pessoa desistiu.
            if let Ok(Ok(Some(paths))) = answer.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| then(this, path, cx));
            }
        })
        .detach();
    }

    /// Escolhas e lugares recentes, para guardar.
    #[must_use]
    pub const fn preferences(&self) -> &ReadingPreferences {
        &self.preferences
    }

    pub(crate) fn change_preferences(
        &mut self,
        cx: &mut Context<'_, Self>,
        change: impl FnOnce(&mut ReadingPreferences),
    ) {
        change(&mut self.preferences);
        cx.emit(ReaderEvent::PreferencesChanged);
        cx.notify();
    }

    /// Indica se há uma leitura em andamento.
    #[must_use]
    pub fn is_reading(&self) -> bool {
        self.active().is_some()
    }

    /// Indica se o cancelamento foi pedido e a leitura ainda não parou.
    #[must_use]
    pub fn is_cancelling(&self) -> bool {
        let run = self.active();
        run.is_some_and(|run| run.control.is_cancelled())
    }

    /// Quantos itens não puderam ser lidos.
    #[must_use]
    pub fn issue_count(&self) -> u64 {
        match (&self.run, self.outcome()) {
            (Some(run), _) => run.progress.issues,
            (None, Some(outcome)) => outcome.issues.total(),
            (None, None) => 0,
        }
    }

    pub(crate) const fn disks(&self) -> &Disks {
        &self.disks
    }

    /// Andamento da leitura ou da pasta que a pessoa pediu para reler.
    pub(crate) fn shown_progress(&self, cx: &App) -> Option<ShownProgress<'_>> {
        let Some(run) = self.active() else {
            return self.live.shown_progress();
        };
        let place = self.session.read(cx).place();
        Some(ShownProgress {
            name: place.map(|place| place.name.clone()).unwrap_or_default(),
            progress: &run.progress,
            expected: run.expected,
        })
    }

    pub(crate) fn is_waiting(&self) -> bool {
        self.run.as_ref().is_some_and(|run| run.is_waiting)
    }

    /// Indica se a última leitura foi cancelada, com o resultado pronto ou não.
    pub(crate) fn was_cancelled(&self) -> bool {
        match &self.run {
            Some(run) => run.is_stopping,
            None => self.outcome().is_some_and(|outcome| outcome.is_cancelled),
        }
    }

    /// Resultado da última leitura, se nenhuma estiver em andamento.
    pub(crate) fn outcome(&self) -> Option<&Outcome> {
        self.outcome.as_ref().filter(|_| self.run.is_none())
    }

    pub(crate) const fn failure(&self) -> Option<&Failure> {
        self.failure.as_ref()
    }

    pub(crate) const fn is_notice_closed(&self) -> bool {
        self.is_notice_closed
    }

    pub(crate) fn close_notice(&mut self, cx: &mut Context<'_, Self>) {
        self.is_notice_closed = true;
        self.failure = None;
        cx.notify();
    }

    fn follow(&self, cx: &Context<'_, Self>) {
        if let Some(run) = &self.run {
            let session = self.session.read(cx);
            run.control.follow(session.visible_folders());
            run.control.outline(session.folder().clone());
        }
    }

    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        let Some(run) = &mut self.run else {
            return;
        };
        run.progress = run.control.progress();
        run.is_waiting = run.progress.engine.is_none();
        let preview = run.control.preview();
        let is_new = match (&preview, &run.shown) {
            (Some(new), Some(old)) => !Arc::ptr_eq(new, old),
            // Antes do primeiro item não há nada melhor que o que está na tela.
            (new, _) => new.is_some() && run.progress.items > 0,
        };
        if is_new && let Some(preview) = preview {
            run.shown = Some(preview.clone());
            let reading = run.reading;
            self.session.update(cx, |session, cx| {
                session.show_preview(reading, preview, cx);
            });
        }
        cx.notify();
    }

    fn finish(&mut self, path: &Path, result: Result<Scan, ScanError>, cx: &mut Context<'_, Self>) {
        let Some(run) = self.run.take() else {
            return;
        };
        match result {
            Ok(scan) => {
                self.outcome = Some(Outcome {
                    issues: Arc::new(scan.issues),
                    is_cancelled: scan.cancelled,
                    engine: scan.engine,
                    fallback: scan.fallback,
                });
                if !scan.cancelled {
                    let disk = scan.tree.root().disk();
                    self.change_preferences(cx, |preferences| preferences.remember(path, disk));
                }
                self.read_at = Some(Timestamp::now());
                let tree = Arc::new(scan.tree);
                self.session.update(cx, |session, cx| {
                    if scan.cancelled {
                        session.show_cancelled(run.reading, tree, cx);
                    } else {
                        session.show_tree(run.reading, tree, cx);
                    }
                });
                // O espaço livre pode ter mudado durante a leitura.
                self.refresh_disks(cx);
            }
            Err(error) => {
                self.failure = Some(Failure {
                    path: path.to_owned(),
                    reason: reason(&error),
                });
                // O lugar pode ter sumido entre duas leituras. A anterior continua.
                self.session.update(cx, |session, cx| {
                    if !matches!(session.content(), Content::Ready(_)) {
                        session.close(cx);
                    }
                });
            }
        }
        cx.notify();
    }

    fn translate_place(&mut self, cx: &mut Context<'_, Self>) {
        self.session.update(cx, |session, cx| {
            if let Some(place) = session.place() {
                let name = place_name(&place.path);
                session.rename(name, cx);
            }
        });
        cx.notify();
    }
}

fn reason(error: &ScanError) -> FailureReason {
    match error {
        ScanError::Root { source, .. } => match source.kind() {
            io::ErrorKind::NotFound => FailureReason::Missing,
            io::ErrorKind::PermissionDenied => FailureReason::Denied,
            // Um leitor de cartão vazio ou um disco que foi tirado.
            _ if cfg!(windows) && matches!(source.raw_os_error(), Some(21 | 55 | 67)) => {
                FailureReason::Missing
            }
            _ => FailureReason::Other,
        },
        ScanError::NotADir(_) => FailureReason::NotFolder,
        ScanError::Tree(_) => FailureReason::TooManyItems,
        ScanError::Threads(_) => FailureReason::Other,
    }
}
