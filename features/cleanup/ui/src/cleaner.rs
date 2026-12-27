//! Em que ponto a limpeza está, e o que acontece entre um ponto e outro.

use crate::{
    check::{Checked, Cleaned, Order},
    confirm::ask,
    report::Report,
    rows::list_rows,
    table::{ItemTable, Layout},
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, SharedString,
    Subscription, Task, Window,
};
use hectare_core::{ByteSize, Tree};
use hectare_ops::{Method, Progress, has_trash};
use hectare_session::{CleanupList, Content, Session};
use std::{path::PathBuf, sync::Arc, time::Duration};

mod adding;
#[cfg(test)]
mod tests;

/// Intervalo entre duas atualizações do andamento.
const REFRESH: Duration = Duration::from_millis(100);

/// O que a janela precisa saber.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanerEvent {
    /// A pessoa quer voltar para a tela Explorar.
    Explore,
    /// Algo saiu do disco, e o espaço livre mudou.
    Cleaned,
}

/// Uma conferência ou limpeza em andamento. Soltar este valor a interrompe.
pub(crate) struct Run {
    pub progress: Arc<Progress>,
    _work: Task<()>,
    _refresh: Task<()>,
}

impl Drop for Run {
    fn drop(&mut self) {
        self.progress.stop();
    }
}

/// O que está sendo apagado, para mostrar o andamento.
pub(crate) struct Cleaning {
    pub method: Method,
    /// Caminho de cada item, na ordem em que saem.
    pub paths: Vec<SharedString>,
    pub files: u64,
}

/// Ponto em que a limpeza está.
pub(crate) enum Stage {
    /// A pessoa está mudando a lista.
    List,
    /// Os itens estão sendo conferidos no disco.
    Checking(Run),
    /// A pergunta está aberta.
    Asking {
        checked: Checked,
        method: Method,
        is_understood: bool,
    },
    Cleaning(Run, Cleaning),
    Done(Report),
}

/// Um aviso sobre a lista.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Refused {
    pub title: SharedString,
    pub detail: SharedString,
}

/// A tela de limpeza. É a única que apaga, e sempre depois de perguntar.
pub struct Cleaner {
    pub(crate) session: Entity<Session>,
    pub(crate) stage: Stage,
    pub(crate) refused: Option<Refused>,
    /// Quanto os itens marcados liberam, e quantos são.
    pub(crate) chosen: (ByteSize, usize),
    pub(crate) list: Entity<ItemTable>,
    pub(crate) left: Entity<ItemTable>,
    pub(crate) focus: FocusHandle,
    /// Se a tabela estava na tela no último desenho.
    pub(crate) showed_list: bool,
    /// `None` enquanto não se sabe.
    pub(crate) has_trash: Option<bool>,
    /// Pastas do próprio Hectare, que nunca saem.
    own: Vec<PathBuf>,
    shown: Option<(Arc<Tree>, CleanupList)>,
    _finding_trash: Task<()>,
    _subscriptions: [Subscription; 1],
}

impl EventEmitter<CleanerEvent> for Cleaner {}

impl Cleaner {
    /// Cria a tela. `own` são as pastas do próprio programa.
    pub fn new(
        session: Entity<Session>,
        own: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let search = cx.background_spawn(async { has_trash() });
        let finding_trash = cx.spawn(async move |this, cx| {
            let found = search.await;
            // Só falha se a janela já fechou.
            let _ = this.update(cx, |this, cx| {
                this.has_trash = Some(found);
                cx.notify();
            });
        });
        Self {
            stage: Stage::List,
            refused: None,
            chosen: (ByteSize::ZERO, 0),
            list: cx.new(|cx| ItemTable::new(session.clone(), Layout::List, window, cx)),
            left: cx.new(|cx| ItemTable::new(session.clone(), Layout::Left, window, cx)),
            focus: cx.focus_handle(),
            showed_list: false,
            has_trash: None,
            own,
            shown: None,
            _finding_trash: finding_trash,
            _subscriptions: [cx.observe(&session, |this, _, cx| this.refresh(cx))],
            session,
        }
    }

    /// Indica se algo está sendo conferido ou apagado. Até terminar, nada pode
    /// ser lido de novo.
    #[must_use]
    pub const fn is_busy(&self) -> bool {
        matches!(
            self.stage,
            Stage::Checking(_) | Stage::Asking { .. } | Stage::Cleaning(..)
        )
    }

    /// Indica se dá para sair da tela pelo botão da barra. O andamento e o
    /// resultado têm os próprios botões.
    #[must_use]
    pub const fn can_leave(&self) -> bool {
        matches!(self.stage, Stage::List)
    }

    /// Prepara a tela para ser aberta. Um resultado já visto dá lugar à lista.
    pub fn open(&mut self, cx: &mut Context<'_, Self>) {
        if matches!(self.stage, Stage::Done(_)) {
            self.show_list(cx);
        }
    }

    /// Indica se a tabela da lista está na tela. Ela continua atrás da pergunta.
    pub(crate) fn shows_list(&self, cx: &App) -> bool {
        !matches!(self.stage, Stage::Cleaning(..) | Stage::Done(_))
            && !self.session.read(cx).cleanup().is_empty()
    }

    pub(crate) fn show_list(&mut self, cx: &mut Context<'_, Self>) {
        self.stage = Stage::List;
        self.refresh(cx);
        cx.notify();
    }

    /// Acompanha a lista e a árvore.
    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        let session = self.session.read(cx);
        let (list, tree) = (session.cleanup(), session.content());
        let Content::Ready(tree) = tree else {
            self.shown = None;
            return;
        };
        let is_same =
            |(old, items): &(Arc<Tree>, CleanupList)| Arc::ptr_eq(old, tree) && items == list;
        if self.shown.as_ref().is_some_and(is_same) {
            return;
        }
        let checked = list.iter().filter(|(_, checked)| *checked);
        let checked: Vec<_> = checked.map(|(item, _)| item.clone()).collect();
        self.chosen = (tree.freed_by(&tree.find_all(&checked)), checked.len());
        let rows = list_rows(tree, list);
        self.shown = Some((tree.clone(), list.clone()));
        self.list.update(cx, |table, cx| table.show(rows, cx));
        cx.notify();
    }

    /// Confere os itens marcados e, se algum puder sair, pergunta.
    pub(crate) fn start(
        &mut self,
        method: Method,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let session = self.session.read(cx);
        let (Stage::List, true, Content::Ready(tree), Some(place)) = (
            &self.stage,
            session.can_clean(),
            session.content(),
            session.place(),
        ) else {
            return;
        };
        let items = session.cleanup().iter();
        let order = Order {
            tree: tree.clone(),
            root: place.path.clone(),
            items: items
                .filter(|(_, checked)| *checked)
                .map(|(item, _)| item.clone())
                .collect(),
            own: self.own.clone(),
        };
        if order.items.is_empty() {
            return;
        }
        self.refused = None;
        let progress = Arc::new(Progress::default());
        let work = cx.background_spawn({
            let progress = progress.clone();
            async move { order.check(&progress) }
        });
        let work = cx.spawn_in(window, async move |this, cx| {
            let checked = work.await;
            let _ = this.update_in(cx, |this, window, cx| match checked {
                Some(checked) => this.ask(checked, method, window, cx),
                None => {
                    this.show_list(cx);
                    this.refuse_all(cx);
                }
            });
        });
        self.stage = Stage::Checking(run(progress, work, cx));
        cx.notify();
    }

    fn ask(
        &mut self,
        checked: Checked,
        method: Method,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        // A pessoa pode ter desistido enquanto a conferência terminava.
        if !matches!(&self.stage, Stage::Checking(run) if !run.progress.is_stopped()) {
            self.show_list(cx);
            return;
        }
        if checked.plan.items().is_empty() {
            // Nada pode sair, então não há o que perguntar. O resultado diz por quê.
            let cleaned = checked.clean(method, &Progress::default());
            self.finish(cleaned, method, cx);
            return;
        }
        let this = cx.entity();
        // A pergunta lê esta entidade, que só fica livre depois daqui.
        window.defer(cx, move |window, cx| {
            ask(&this, &checked, method, window, cx);
            this.update(cx, |cleaner, cx| {
                cleaner.stage = Stage::Asking {
                    checked,
                    method,
                    is_understood: false,
                };
                cx.notify();
            });
        });
    }

    pub(crate) fn is_understood(&self) -> bool {
        matches!(
            self.stage,
            Stage::Asking {
                is_understood: true,
                ..
            }
        )
    }

    pub(crate) fn understand(&mut self, understood: bool, cx: &mut Context<'_, Self>) {
        if let Stage::Asking { is_understood, .. } = &mut self.stage {
            *is_understood = understood;
            cx.notify();
        }
    }

    /// Volta para a lista sem apagar nada.
    pub(crate) fn give_up(&mut self, cx: &mut Context<'_, Self>) {
        if matches!(self.stage, Stage::Asking { .. } | Stage::Checking(_)) {
            self.show_list(cx);
        }
    }

    /// Apaga o que a pessoa confirmou.
    pub(crate) fn confirm(&mut self, cx: &mut Context<'_, Self>) {
        let is_ready = match &self.stage {
            Stage::Asking {
                method,
                is_understood,
                ..
            } => *method == Method::Trash || *is_understood,
            _ => false,
        };
        if !is_ready {
            return;
        }
        let Stage::Asking {
            checked, method, ..
        } = std::mem::replace(&mut self.stage, Stage::List)
        else {
            return;
        };
        let session = self.session.read(cx);
        let paths = checked.plan.items().iter();
        let paths = paths.map(|item| session.full_path(item.item()).unwrap_or_default().into());
        let cleaning = Cleaning {
            method,
            paths: paths.collect(),
            files: checked.plan.files(),
        };
        let progress = Arc::new(Progress::default());
        let work = cx.background_spawn({
            let progress = progress.clone();
            async move { checked.clean(method, &progress) }
        });
        let work = cx.spawn(async move |this, cx| {
            let cleaned = work.await;
            let _ = this.update(cx, |this, cx| this.finish(cleaned, method, cx));
        });
        self.stage = Stage::Cleaning(run(progress, work, cx), cleaning);
        cx.notify();
    }

    /// Pede para parar. A tela muda quando o item que está no meio terminar.
    pub(crate) fn stop(&mut self, cx: &mut Context<'_, Self>) {
        match &self.stage {
            Stage::Cleaning(run, _) => run.progress.stop(),
            Stage::Checking(_) => self.show_list(cx),
            _ => {}
        }
        cx.notify();
    }

    fn finish(&mut self, cleaned: Cleaned, method: Method, cx: &mut Context<'_, Self>) {
        let (report, rows) = Report::new(&cleaned, method);
        self.stage = Stage::Done(report);
        self.left.update(cx, |table, cx| table.show(rows, cx));
        if let Some(new) = cleaned.new {
            self.session.update(cx, |session, cx| {
                session.show_cleaned(&cleaned.old, new, cx)
            });
            cx.emit(CleanerEvent::Cleaned);
        }
        cx.notify();
    }
}

fn run(progress: Arc<Progress>, work: Task<()>, cx: &Context<'_, Cleaner>) -> Run {
    let refresh = cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(REFRESH).await;
            if this.update(cx, |_, cx| cx.notify()).is_err() {
                break;
            }
        }
    });
    Run {
        progress,
        _work: work,
        _refresh: refresh,
    }
}

impl Focusable for Cleaner {
    /// A lista ou, quando ela não está na tela, a tela inteira. Sem foco, os
    /// atalhos da janela parariam.
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        if self.shows_list(cx) {
            self.list.focus_handle(cx)
        } else {
            self.focus.clone()
        }
    }
}
