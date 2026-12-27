//! Uma leitura salva no lugar da que vem do disco.

use super::{Following, Live, Outcome, Reader, ReaderEvent};
use crate::disks::place_name;
use gpui_kit::Context;
use hectare_core::{Timestamp, Tree};
use hectare_scan::{Issues, UsedEngine};
use hectare_session::{DiskSpace, Place};
use std::{path::PathBuf, sync::Arc};

impl Reader {
    /// Mostra uma leitura feita em `taken`, sem ler o disco. A que estiver em
    /// andamento é cancelada, e o disco deixa de ser acompanhado.
    pub fn show_saved(
        &mut self,
        path: PathBuf,
        tree: Arc<Tree>,
        taken: Timestamp,
        disk: Option<DiskSpace>,
        cx: &mut Context<'_, Self>,
    ) {
        self.run = None;
        self.live = Live::default();
        self.failure = None;
        self.is_notice_closed = false;
        self.read_at = Some(taken);
        self.outcome = Some(Outcome {
            issues: Arc::new(Issues::of_saved(&tree)),
            is_cancelled: false,
            engine: UsedEngine::Folders,
            fallback: None,
        });
        let place = Place {
            name: place_name(&path),
            path,
        };
        self.session.update(cx, |session, cx| {
            session.show_saved(place, tree, taken, disk, cx);
        });
        cx.emit(ReaderEvent::Started);
        cx.notify();
    }

    /// Data do que está na tela. Enquanto o disco é acompanhado, é agora.
    #[must_use]
    pub fn date(&self) -> Timestamp {
        match (self.following(), self.read_at) {
            (Following::On, _) | (_, None) => Timestamp::now(),
            (_, Some(read_at)) => read_at,
        }
    }
}
