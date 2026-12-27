//! Acompanha o que foi lido: relê as pastas que mudaram enquanto o programa está
//! aberto.
//!
//! Os avisos do sistema só dizem onde olhar. Eles se juntam aqui e viram uma
//! releitura de cada vez, em segundo plano, com um descanso proporcional ao que
//! ela custou.

use super::{Failure, Reader, ShownProgress, reason};
use gpui_kit::{AppContext as _, Context, SharedString, Task};
use hectare_core::{ItemPath, Tree};
use hectare_scan::{Anchor, Changes, Control, Options, Progress, ScanError, Watch, rescan};
use hectare_session::Content;
use std::{
    num::NonZeroUsize,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

#[cfg(test)]
mod tests;

/// De quanto em quanto tempo os avisos são recolhidos.
const TICK: Duration = Duration::from_millis(250);

/// De quanto em quanto tempo se confere se o disco continua conectado.
const CHECK: Duration = Duration::from_secs(5);

/// Descanso depois de uma releitura, em relação ao que ela custou. Com isto, um
/// disco que não para de mudar ocupa no máximo 5% de um núcleo.
const REST: u32 = 20;

/// Menor descanso. Refazer a tabela e o gráfico também custa, e duas trocas por
/// segundo já parecem imediatas.
const MIN_REST: Duration = Duration::from_millis(500);

/// Maior descanso. Uma pasta enorme que chegou de uma vez custa caro só uma vez,
/// e o resto do disco não pode ficar parado por minutos.
const MAX_REST: Duration = Duration::from_secs(10);

/// Uma releitura pedida pela pessoa só mostra o andamento depois disto.
const PATIENCE: Duration = Duration::from_millis(300);

/// Se o que está na tela acompanha o disco.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Following {
    /// Não acompanha: está desligado, nada foi lido até o fim ou o sistema não
    /// avisa sobre mudanças neste lugar.
    #[default]
    Off,
    /// Acompanha.
    On,
    /// Foram mudanças demais. Só outra leitura volta a deixar tudo em dia.
    Paused,
    /// O lugar não está mais lá.
    Lost {
        /// É um disco inteiro, e não uma pasta.
        is_disk: bool,
    },
}

/// O acompanhamento do lugar aberto. Trocar este valor encerra tudo.
#[derive(Default)]
pub(super) struct Live {
    following: Following,
    watch: Option<Watch>,
    anchor: Option<Anchor>,
    /// Pastas ignoradas na leitura que está na tela.
    pub(super) ignored: Vec<PathBuf>,
    /// O que falta reler.
    waiting: Changes,
    /// Pasta que a pessoa pediu para reler e ainda está em `waiting`.
    asked: Option<ItemPath>,
    rereading: Option<Rereading>,
    rest_until: Option<Instant>,
    /// Uma limpeza está em andamento, e a árvore não pode ser trocada.
    is_held: bool,
    /// O espaço livre pode ter mudado.
    is_space_old: bool,
    last_check: Option<Instant>,
    checking: Option<Task<()>>,
    tick: Option<Task<()>>,
}

/// Uma releitura em andamento.
struct Rereading {
    control: Arc<Control>,
    changes: Changes,
    /// O que a pessoa pediu, se foi ela.
    asked: Option<Asked>,
    _work: Task<()>,
}

struct Asked {
    folder: ItemPath,
    name: SharedString,
    /// Presente quando já passou tempo suficiente para mostrar.
    progress: Option<Progress>,
    _refresh: Task<()>,
}

impl Drop for Rereading {
    fn drop(&mut self) {
        self.control.cancel();
    }
}

impl Live {
    pub(super) fn shown_progress(&self) -> Option<ShownProgress<'_>> {
        let asked = self.rereading.as_ref()?.asked.as_ref()?;
        Some(ShownProgress {
            name: asked.name.clone(),
            progress: asked.progress.as_ref()?,
            expected: None,
        })
    }

    /// Solta os avisos e o que falta reler.
    fn stop(&mut self, following: Following) {
        self.following = following;
        self.watch = None;
        self.waiting = Changes::default();
        self.asked = None;
        self.rereading = None;
    }
}

impl Reader {
    /// Se o que está na tela acompanha o disco.
    #[must_use]
    pub const fn following(&self) -> Following {
        self.live.following
    }

    /// Lê do disco uma pasta que já está na tela, com tudo que há nela.
    pub fn reread(&mut self, folder: ItemPath, cx: &mut Context<'_, Self>) {
        if self.run.is_some() || self.tree(cx).is_none() {
            return;
        }
        self.live.waiting.extend(Changes::folder(folder.clone()));
        self.live.asked = Some(folder);
        self.live.rest_until = None;
        self.reread_waiting(cx);
    }

    /// Impede que a árvore seja trocada, ou volta a permitir. O que mudar
    /// enquanto isso espera.
    pub fn hold(&mut self, is_held: bool, cx: &mut Context<'_, Self>) {
        self.live.is_held = is_held;
        self.reread_waiting(cx);
    }

    /// Liga ou desliga o acompanhamento.
    pub(crate) fn set_follow(&mut self, follow: bool, cx: &mut Context<'_, Self>) {
        self.change_preferences(cx, |preferences| preferences.follow = follow);
        if follow {
            self.follow_again(cx);
        } else {
            self.live.stop(Following::Off);
            self.live.anchor = None;
            self.live.tick = None;
            self.live.checking = None;
            self.session
                .update(cx, |session, cx| session.set_connected(true, cx));
        }
    }

    /// Passa a acompanhar o que `watch` vê.
    pub(super) fn start_following(&mut self, watch: Watch, cx: &mut Context<'_, Self>) {
        self.live.following = Following::On;
        self.live.anchor = Some(watch.anchor().clone());
        self.live.watch = Some(watch);
        self.live.last_check = Some(cx.background_executor().now());
        self.live.tick = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                // Só falha se a janela já fechou.
                if this.update(cx, Self::tick).is_err() {
                    break;
                }
            }
        }));
        self.watch_shown(cx);
        cx.notify();
    }

    /// Começa a acompanhar uma árvore que já estava na tela. Como não se sabe o
    /// que mudou até aqui, tudo é relido, pasta por pasta.
    fn follow_again(&mut self, cx: &mut Context<'_, Self>) {
        let session = self.session.read(cx);
        let is_whole = self.outcome().is_some_and(|outcome| !outcome.is_cancelled);
        let (Some(place), Some(_), true) = (session.place(), self.tree(cx), is_whole) else {
            return;
        };
        let path = place.path.clone();
        let opening = cx.background_spawn(async move { Watch::new(&path) });
        self.live.checking = Some(cx.spawn(async move |this, cx| {
            let watch = opening.await;
            let _ = this.update(cx, |this, cx| {
                this.live.checking = None;
                if let Ok(watch) = watch {
                    this.session
                        .update(cx, |session, cx| session.set_connected(true, cx));
                    this.live.waiting.extend(Changes::folder(ItemPath::root()));
                    this.start_following(watch, cx);
                }
            });
        }));
    }

    /// Avisa quais pastas estão na tela, onde só elas podem ser acompanhadas.
    pub(super) fn watch_shown(&mut self, cx: &Context<'_, Self>) {
        if !Watch::COVERS_EVERYTHING
            && let Some(watch) = &mut self.live.watch
        {
            watch.show(self.session.read(cx).visible_folders());
        }
    }

    /// A árvore que dá para atualizar. Uma leitura salva é de outra data, e não
    /// acompanha nada.
    fn tree(&self, cx: &Context<'_, Self>) -> Option<Arc<Tree>> {
        let session = self.session.read(cx);
        match session.content() {
            Content::Ready(tree) if session.taken().is_none() => Some(tree.clone()),
            _ => None,
        }
    }

    fn tick(&mut self, cx: &mut Context<'_, Self>) {
        let now = cx.background_executor().now();
        let mut has_stopped = false;
        if let Some(watch) = &self.live.watch
            && watch.has_notices()
        {
            let notices = watch.take();
            self.live.waiting.extend(notices.changes);
            has_stopped = notices.stopped;
            if notices.lost || self.live.waiting.len() > Changes::LIMIT {
                self.pause(cx);
            }
        }
        let is_time = self
            .live
            .last_check
            .is_none_or(|last| now.duration_since(last) >= CHECK);
        if has_stopped || is_time {
            self.live.last_check = Some(now);
            self.check_place(has_stopped, cx);
            if std::mem::take(&mut self.live.is_space_old) {
                self.refresh_disks(cx);
            }
        }
        self.reread_waiting(cx);
    }

    /// Desiste de acompanhar. O que está na tela fica como está.
    fn pause(&mut self, cx: &mut Context<'_, Self>) {
        self.live.stop(Following::Paused);
        cx.notify();
    }

    /// Confere se o lugar continua lá, fora da thread da tela: um disco que não
    /// responde pode demorar.
    fn check_place(&mut self, has_stopped: bool, cx: &mut Context<'_, Self>) {
        let (Some(anchor), None) = (self.live.anchor.clone(), &self.live.checking) else {
            return;
        };
        let check = cx.background_spawn(async move { anchor.is_in_place() });
        self.live.checking = Some(cx.spawn(async move |this, cx| {
            let is_in_place = check.await;
            let _ = this.update(cx, |this, cx| {
                this.live.checking = None;
                this.place_checked(is_in_place, has_stopped, cx);
            });
        }));
    }

    fn place_checked(&mut self, is_in_place: bool, has_stopped: bool, cx: &mut Context<'_, Self>) {
        let is_lost = matches!(self.live.following, Following::Lost { .. });
        match (is_in_place, is_lost) {
            (true, true) => self.follow_again(cx),
            // O lugar está lá, mas o sistema não avisa mais.
            (true, false) if has_stopped => self.pause(cx),
            (false, false) => {
                let is_disk = self.session.read(cx).disk().is_some();
                self.live.stop(Following::Lost { is_disk });
                self.session
                    .update(cx, |session, cx| session.set_connected(false, cx));
                cx.notify();
            }
            (true, false) | (false, true) => {}
        }
    }

    /// Relê o que está à espera, se for hora.
    fn reread_waiting(&mut self, cx: &mut Context<'_, Self>) {
        let now = cx.background_executor().now();
        let live = &self.live;
        let is_resting = live.rest_until.is_some_and(|until| now < until);
        if live.waiting.is_empty() || live.rereading.is_some() || live.is_held || is_resting {
            return;
        }
        let Some(tree) = self.tree(cx) else {
            return;
        };
        let asked = self.live.asked.take();
        let changes = std::mem::take(&mut self.live.waiting);
        let options = Options {
            // Sem pressa, para não disputar o computador com quem está mudando o
            // disco. O que a pessoa pediu vai na velocidade de uma leitura.
            threads: asked.is_none().then_some(NonZeroUsize::MIN),
            ignored: self.live.ignored.clone(),
            ..Options::default()
        };
        let control = Arc::new(Control::new());
        let work = cx.background_spawn({
            let (tree, changes, control) = (tree.clone(), changes.clone(), control.clone());
            async move {
                let start = Instant::now();
                let result = rescan(&tree, &changes, &options, &control);
                (result, start.elapsed())
            }
        });
        let work = cx.spawn(async move |this, cx| {
            let (result, cost) = work.await;
            let _ = this.update(cx, |this, cx| this.reread_done(&tree, result, cost, cx));
        });
        self.live.rereading = Some(Rereading {
            control,
            changes,
            asked: asked.map(|folder| self.ask(folder, cx)),
            _work: work,
        });
    }

    /// Prepara o andamento do que a pessoa pediu.
    fn ask(&self, folder: ItemPath, cx: &Context<'_, Self>) -> Asked {
        let own = folder.names().last();
        let own = own.map(|name| String::from_utf8_lossy(name).into_owned().into());
        let place = || {
            self.session
                .read(cx)
                .place()
                .map(|place| place.name.clone())
        };
        let refresh = cx.spawn(async move |this, cx| {
            let mut wait = PATIENCE;
            loop {
                cx.background_executor().timer(wait).await;
                wait = super::REFRESH;
                if this.update(cx, Self::refresh_asked).is_err() {
                    break;
                }
            }
        });
        Asked {
            folder,
            name: own.or_else(place).unwrap_or_default(),
            progress: None,
            _refresh: refresh,
        }
    }

    fn refresh_asked(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(Rereading { control, asked, .. }) = &mut self.live.rereading
            && let Some(asked) = asked
        {
            asked.progress = Some(control.progress());
            cx.notify();
        }
    }

    fn reread_done(
        &mut self,
        old: &Arc<Tree>,
        result: Result<Option<Tree>, ScanError>,
        cost: Duration,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(mut done) = self.live.rereading.take() else {
            return;
        };
        let asked = done.asked.take();
        if asked.is_none() {
            let rest = (cost * REST).clamp(MIN_REST, MAX_REST);
            self.live.rest_until = Some(cx.background_executor().now() + rest);
        }
        let is_shown = match result {
            // Uma limpeza começou no meio. A troca fica para depois dela.
            Ok(Some(_)) if self.live.is_held => false,
            Ok(Some(new)) => self.session.update(cx, |session, cx| {
                session.update_tree(old, Arc::new(new), cx)
            }),
            // Nada do que foi avisado está na árvore.
            Ok(None) => true,
            Err(error) => {
                self.reread_failed(&error, cx);
                return;
            }
        };
        if is_shown {
            self.live.is_space_old = true;
            if asked.is_some() {
                self.refresh_disks(cx);
            }
        } else {
            self.live.waiting.extend(std::mem::take(&mut done.changes));
            self.live.asked = self.live.asked.take().or(asked.map(|asked| asked.folder));
        }
        self.reread_waiting(cx);
        cx.notify();
    }

    fn reread_failed(&mut self, error: &ScanError, cx: &mut Context<'_, Self>) {
        match (error, &self.live.anchor) {
            (ScanError::Root { .. } | ScanError::NotADir(_), Some(_)) => {
                self.check_place(true, cx);
            }
            (_, Some(_)) => self.pause(cx),
            (_, None) => {
                let place = self.session.read(cx).place();
                self.failure = place.map(|place| Failure {
                    path: place.path.clone(),
                    reason: reason(error),
                });
            }
        }
        cx.notify();
    }
}
