//! A aba Comparar: quais datas, o que calcular e o que está selecionado.

use crate::{
    Shelf, ShelfEvent,
    changes::{Failure, Shown, Source, View, Wanted, work_out},
    list::{ChangeList, Layout, OpenItem, item_menu},
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription,
    Task, Window,
};
use hectare_charts::{ChartKind, Charts, Coloring, Differences};
use hectare_core::{ItemPath, NodeId, Timestamp};
use hectare_exporter::Exporter;
use hectare_session::{Content, Session};
use hectare_snapshot::{Change, Details, Info, Pair, Row, Saved, VolumeInfo};
use std::{
    path::PathBuf,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

mod footer;
mod page;
mod pickers;

pub use page::view_controls;

/// Um arquivo foi escolhido, e a sessão já está na pasta dele. Falta a janela
/// mudar para a tela Explorar.
#[derive(Clone, Copy, Debug)]
pub enum ComparerEvent {
    /// Mostrar o item selecionado na tela Explorar.
    Explore,
}

/// Uma conta em andamento. Soltar este valor cancela a conta.
struct Job {
    wanted: Wanted,
    cancel: Arc<AtomicBool>,
    _task: Task<()>,
}

impl Job {
    fn give_up(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.give_up();
    }
}

/// O que mudou entre duas datas.
pub struct Comparer {
    session: Entity<Session>,
    shelf: Entity<Shelf>,
    exporter: Entity<Exporter>,
    view: View,
    kinds: [bool; 4],
    /// Fora da vista, nada é calculado.
    is_shown: bool,
    /// Data antiga escolhida. Sem ela, é a última antes da nova.
    before: Option<PathBuf>,
    /// Data nova escolhida. Sem ela, é agora.
    after: Option<PathBuf>,
    /// Leituras abertas de outras pastas.
    extra: Vec<Saved>,
    shown: Option<Shown>,
    failure: Option<(Wanted, Failure)>,
    job: Option<Job>,
    list: Entity<ChangeList>,
    /// O gráfico navega na leitura nova, que pode não ser a que está aberta.
    chart_session: Entity<Session>,
    charts: Entity<Charts>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ComparerEvent> for Comparer {}

impl Comparer {
    /// Cria a tela, ainda fora da vista.
    pub fn new(
        session: Entity<Session>,
        shelf: Entity<Shelf>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let exporter = cx.new(|_| Exporter::default());
        let list = cx.new(|cx| ChangeList::new(session.clone(), window, cx));
        let chart_session = cx.new(|_| Session::default());
        let charts = cx.new(|cx| {
            let menu = Rc::new(item_menu);
            let (kind, coloring) = (ChartKind::Treemap, Coloring::default());
            Charts::new(chart_session.clone(), kind, coloring, menu, cx)
        });
        let subscriptions = vec![
            cx.observe(&session, |this, _, cx| this.refresh(cx)),
            cx.observe(&shelf, |this, _, cx| {
                this.refresh(cx);
                cx.notify();
            }),
            cx.subscribe(&shelf, |this, _, event, cx| match event {
                // "Comparar com agora" parte da leitura que foi aberta.
                ShelfEvent::Opened { saved, .. } => {
                    this.remember(saved.clone());
                    this.before = Some(saved.path.clone());
                    this.after = None;
                    cx.notify();
                }
            }),
            cx.observe(&exporter, |_, _, cx| cx.notify()),
            cx.observe(&list, |_, _, cx| cx.notify()),
            // A legenda e o rodapé acompanham o gráfico.
            cx.observe(&charts, |_, _, cx| cx.notify()),
            cx.observe(&chart_session, Self::follow_chart),
            cx.subscribe(&list, |this, _, OpenItem(item), cx| this.open(*item, cx)),
        ];
        Self {
            session,
            shelf,
            exporter,
            view: View::default(),
            kinds: [true; 4],
            is_shown: false,
            before: None,
            after: None,
            extra: Vec::new(),
            shown: None,
            failure: None,
            job: None,
            list,
            chart_session,
            charts,
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    /// Diz se a tela está à vista. Fora dela, nada é calculado.
    pub fn set_shown(&mut self, is_shown: bool, cx: &mut Context<'_, Self>) {
        if self.is_shown == is_shown {
            return;
        }
        self.is_shown = is_shown;
        if is_shown {
            self.shelf.update(cx, Shelf::refresh);
        }
        self.refresh(cx);
        cx.notify();
    }

    /// Como as mudanças são mostradas.
    #[must_use]
    pub const fn view(&self) -> View {
        self.view
    }

    /// Troca como as mudanças são mostradas.
    pub fn show(&mut self, view: View, cx: &mut Context<'_, Self>) {
        self.view = view;
        self.refresh(cx);
        cx.notify();
    }

    fn toggle(&mut self, kind: usize, cx: &mut Context<'_, Self>) {
        self.kinds[kind] = !self.kinds[kind];
        self.refresh(cx);
        cx.notify();
    }

    /// Guarda uma leitura que não está na pasta do Hectare.
    fn remember(&mut self, saved: Saved) {
        self.extra.retain(|extra| extra.path != saved.path);
        self.extra.push(saved);
    }

    /// Leituras salvas do lugar aberto, da mais nova para a mais antiga.
    fn readings(&self, cx: &App) -> Vec<Saved> {
        let Some(place) = place_info(self.session.read(cx)) else {
            return Vec::new();
        };
        let known = self.shelf.read(cx).saved();
        let extra = self
            .extra
            .iter()
            .filter(|extra| known.iter().all(|saved| saved.path != extra.path));
        let mut readings: Vec<_> = known
            .iter()
            .chain(extra)
            .filter(|saved| saved.info.is_same_place(&place))
            .cloned()
            .collect();
        readings.sort_by_key(|saved| std::cmp::Reverse(saved.info.details.taken));
        readings
    }

    /// As duas datas. A nova é `None` quando é agora.
    fn sides(&self, readings: &[Saved], cx: &App) -> Option<(PathBuf, Option<PathBuf>)> {
        let find = |path: &Option<PathBuf>| {
            let path = path.as_ref()?;
            readings.iter().position(|saved| saved.path == *path)
        };
        let has_now = self.session.read(cx).current_tree().is_some();
        let after = match find(&self.after) {
            None if !has_now => Some(0),
            after => after,
        };
        let before = find(&self.before).filter(|before| Some(*before) != after);
        // A lista vai da mais nova para a mais antiga.
        let before = before.or_else(|| {
            let older = after.map_or(0, |after| after + 1);
            (older < readings.len()).then_some(older)
        });
        let path = |at: usize| Some(readings.get(at)?.path.clone());
        match after {
            None => Some((path(before?)?, None)),
            // Sem nenhuma mais antiga, a escolhida passa a ser a antiga.
            Some(after) => {
                let before = before.or_else(|| after.checked_sub(1))?;
                Some((path(before.max(after))?, Some(path(before.min(after))?)))
            }
        }
    }

    fn wanted(&self, cx: &App) -> Option<Wanted> {
        let readings = self.readings(cx);
        let (before, after) = self.sides(&readings, cx)?;
        let session = self.session.read(cx);
        let after = match after {
            Some(path) => Source::Saved(path),
            None => Source::Now(self.shelf.read(cx).links().current(session, cx)?),
        };
        Some(Wanted {
            before: Source::Saved(before),
            after,
            view: self.view,
            folder: session.folder().clone(),
            kinds: self.kinds,
        })
    }

    /// Calcula de novo se algo mudou. Há uma conta por vez, e quem chega no meio
    /// espera. Se as datas forem outras, a conta em andamento é abandonada.
    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        let wanted = self.wanted(cx);
        let is_stale = match (&self.shown, &wanted) {
            (Some(shown), Some(wanted)) => !shown.wanted.has_same_sides(wanted),
            (shown, None) => shown.is_some(),
            (None, Some(_)) => false,
        };
        if !self.is_shown {
            self.job = None;
            if is_stale {
                // As árvores antigas não podem ficar presas aqui.
                self.clear(cx);
            }
            return;
        }
        let Some(wanted) = wanted else {
            self.job = None;
            self.clear(cx);
            return;
        };
        if let Some(job) = &self.job {
            if !job.wanted.has_same_choice(&wanted) {
                job.give_up();
            }
            return;
        }
        let is_done = |shown: &Shown| shown.wanted.is_same(&wanted);
        let has_failed = |(failed, _): &(Wanted, Failure)| failed.has_same_sides(&wanted);
        if self.shown.as_ref().is_some_and(is_done) || self.failure.as_ref().is_some_and(has_failed)
        {
            return;
        }
        let previous = self.shown.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let work = cx.background_spawn({
            let (wanted, cancel) = (wanted.clone(), cancel.clone());
            async move { work_out(wanted, previous.as_ref(), &cancel) }
        });
        let task = cx.spawn(async move |this, cx| {
            let output = work.await;
            // Só falha se a janela já fechou.
            let _ = this.update(cx, |this, cx| {
                let job = this.job.take();
                match output {
                    Ok(shown) => this.put(shown, cx),
                    Err(Failure::Cancelled) => {}
                    Err(failure) => {
                        this.clear(cx);
                        this.failure = job.map(|job| (job.wanted.clone(), failure));
                    }
                }
                // O que chegou no meio da conta.
                this.refresh(cx);
                cx.notify();
            });
        });
        self.job = Some(Job {
            wanted,
            cancel,
            _task: task,
        });
        cx.notify();
    }

    fn put(&mut self, shown: Shown, cx: &mut Context<'_, Self>) {
        let is_same_view = self
            .shown
            .as_ref()
            .is_some_and(|old| old.wanted.view == shown.wanted.view);
        let layout = Layout::from(shown.wanted.view);
        let selected = match self.list.read(cx).selected_path(cx) {
            Some(path) if is_same_view => Some(path),
            // Ao subir, a pasta de onde se veio fica selecionada.
            _ => self.session.read(cx).selected().cloned(),
        };
        let rows = match shown.wanted.view {
            View::Treemap => Arc::default(),
            View::Folders | View::Files => shown.rows.clone(),
        };
        self.list.update(cx, |list, cx| {
            let compared = Some(shown.compared.clone());
            list.show(layout, compared, rows, selected.as_ref(), cx);
        });
        self.failure = None;
        self.draw(&shown, cx);
        self.shown = Some(shown);
    }

    /// Leva a comparação para o gráfico, ou solta a árvore se ele não está à
    /// vista.
    fn draw(&self, shown: &Shown, cx: &mut Context<'_, Self>) {
        if shown.wanted.view != View::Treemap {
            self.empty_chart(cx);
            return;
        }
        let compared = &shown.compared;
        let is_new = match self.chart_session.read(cx).content() {
            Content::Ready(tree) => !Arc::ptr_eq(tree, &compared.after.tree),
            Content::Empty | Content::Live(_) => true,
        } || !(self.shown.as_ref())
            .is_some_and(|old| Arc::ptr_eq(&old.compared, compared));
        if is_new {
            let find = compared.clone();
            let differences = Differences::new(move |item: NodeId| {
                let row = find.comparison.of(item);
                (row.change != Change::Unknown).then_some(row.difference)
            });
            self.charts.update(cx, |charts, cx| {
                charts.show_differences(Some(differences), cx);
            });
        }
        let place = self.session.read(cx).place().cloned();
        self.chart_session.update(cx, |session, cx| {
            if is_new && let Some(place) = place {
                let taken = compared.after.info.details.taken;
                session.show_saved(place, compared.after.tree.clone(), taken, None, cx);
            }
            session.enter(shown.folder.clone(), cx);
        });
    }

    fn empty_chart(&self, cx: &mut Context<'_, Self>) {
        if matches!(self.chart_session.read(cx).content(), Content::Empty) {
            return;
        }
        self.charts
            .update(cx, |charts, cx| charts.show_differences(None, cx));
        self.chart_session.update(cx, Session::close);
    }

    fn clear(&mut self, cx: &mut Context<'_, Self>) {
        self.failure = None;
        if self.shown.take().is_some() {
            self.list.update(cx, |list, cx| {
                list.show(Layout::default(), None, Arc::default(), None, cx);
            });
            self.empty_chart(cx);
            cx.notify();
        }
    }

    /// Entrar em uma pasta no gráfico vale para a janela inteira.
    fn follow_chart(&mut self, chart: Entity<Session>, cx: &mut Context<'_, Self>) {
        let folder = chart.read(cx).folder().clone();
        if self
            .shown
            .as_ref()
            .is_some_and(|shown| shown.wanted.view == View::Treemap && shown.folder != folder)
        {
            self.enter(folder, cx);
        }
        cx.notify();
    }

    /// Entra em uma pasta que existe no que está aberto.
    fn enter(&self, folder: ItemPath, cx: &mut Context<'_, Self>) {
        self.session.update(cx, |session, cx| {
            if matches!(session.content(), Content::Ready(tree) if tree.find(&folder).is_some()) {
                session.enter(folder, cx);
            }
        });
    }

    /// Entra em uma pasta, ou mostra um arquivo na tela Explorar. O que não
    /// existe mais não abre.
    fn open(&self, item: Pair, cx: &mut Context<'_, Self>) {
        let Some(shown) = &self.shown else {
            return;
        };
        let (compared, path) = (&shown.compared, shown.compared.path(item));
        let (Some(_), Some(path)) = (item.after, path) else {
            return;
        };
        if compared.is_folder(item) {
            self.enter(path, cx);
        } else if compared.is_now()
            && let Some(folder) = path.parent()
        {
            self.session.update(cx, |session, cx| {
                session.enter(folder, cx);
                session.select(Some(path), cx);
            });
            cx.emit(ComparerEvent::Explore);
        }
    }

    /// Salva o que está aberto. A data que está na tela continua escolhida, ou a
    /// comparação passaria a ser com a leitura que acabou de ser salva.
    fn save(&mut self, cx: &mut Context<'_, Self>) {
        if let Some((before, _)) = self.sides(&self.readings(cx), cx) {
            self.before = Some(before);
        }
        let session = self.session.read(cx);
        let current = self.shelf.read(cx).links().current(session, cx);
        self.shelf.update(cx, |shelf, cx| shelf.save(current, cx));
    }

    /// Pergunta por um arquivo e o usa como a data antiga.
    fn choose_file(&self, cx: &mut Context<'_, Self>) {
        let (this, place) = (cx.weak_entity(), place_info(self.session.read(cx)));
        self.shelf.update(cx, |shelf, cx| {
            shelf.choose_file(
                move |shelf, path, cx| {
                    shelf.start(
                        move || Saved::open(path),
                        move |shelf, opened, cx| {
                            let saved = match opened {
                                Ok(saved) => saved,
                                Err(error) => return shelf.fail_to_read(&error),
                            };
                            if !place.is_some_and(|place| saved.info.is_same_place(&place)) {
                                shelf.refuse(&saved);
                                return;
                            }
                            // A tela lê a lista, que ainda está sendo alterada.
                            cx.defer(move |cx| {
                                let _ = this.update(cx, |this, cx| {
                                    this.before = Some(saved.path.clone());
                                    this.remember(saved);
                                    this.refresh(cx);
                                    cx.notify();
                                });
                            });
                        },
                        cx,
                    );
                },
                cx,
            );
        });
    }

    /// O que está selecionado, na lista ou no gráfico.
    fn selected(&self, cx: &App) -> Option<(ItemPath, Row)> {
        let shown = self.shown.as_ref()?;
        if shown.wanted.view == View::Treemap {
            let path = self.chart_session.read(cx).selected()?.clone();
            let row = shown.compared.row(&path)?;
            return Some((path, row));
        }
        let list = self.list.read(cx);
        Some((list.selected_path(cx)?, list.selected(cx)?))
    }
}

/// O lugar aberto, para achar as leituras dele.
fn place_info(session: &Session) -> Option<Info> {
    let Content::Ready(tree) = session.content() else {
        return None;
    };
    let details = Details {
        taken: Timestamp::now(),
        volume: VolumeInfo::default(),
    };
    Some(Info::of(tree, details))
}

impl Focusable for Comparer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.shown {
            Some(shown) if shown.wanted.view == View::Treemap => self.charts.focus_handle(cx),
            Some(shown) if !shown.rows.is_empty() => self.list.focus_handle(cx),
            _ => self.focus.clone(),
        }
    }
}
