//! As leituras salvas vistas pela janela: abrir, comparar e voltar.

use super::{Main, Page};
use gpui_kit::{Context, Entity, Window};
use hectare_scan::volume_of;
use hectare_scan_ui::{Reader, place_name};
use hectare_session::DiskSpace;
use hectare_snapshot::Library;
use hectare_snapshot_ui::{Links, ShelfEvent};
use std::rc::Rc;

/// O que as telas de comparação precisam saber das outras partes.
pub(super) fn links(library: Option<Library>, reader: &Entity<Reader>) -> Links {
    let reader = reader.clone();
    Links {
        library,
        volume: |path| volume_of(path)?.id,
        name: place_name,
        date: Rc::new(move |cx| reader.read(cx).date()),
    }
}

impl Main {
    /// Uma leitura começou. Vai para a tela de quem a pediu.
    pub(super) fn show_reading(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let page = if std::mem::take(&mut self.is_for_compare) {
            Page::Compare
        } else {
            Page::Explore
        };
        self.show(page, window, cx);
    }

    /// Mostra uma leitura salva no lugar do que está aberto.
    pub(super) fn open_saved(&mut self, event: &ShelfEvent, cx: &mut Context<'_, Self>) {
        let ShelfEvent::Opened { saved, tree } = event;
        if self.cleaner.read(cx).is_busy() {
            return;
        }
        self.is_for_compare = false;
        let details = saved.info.details;
        let (path, tree) = (saved.info.path(), tree.clone());
        let disk = details.volume.space;
        let disk = disk.map(|(total, free)| DiskSpace { total, free });
        self.reader.update(cx, |reader, cx| {
            reader.show_saved(path, tree, details.taken, disk, cx);
        });
    }

    /// Lê o disco e volta para a comparação, que já sabe qual é a data antiga.
    pub(super) fn compare_with_now(&mut self, cx: &mut Context<'_, Self>) {
        self.read_again(cx);
        // Sem poder ler agora, nada foi pedido.
        self.is_for_compare = self.reader.read(cx).is_reading();
    }

    pub(super) fn show_saved(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.page != Page::Saved {
            self.before_saved = self.page;
            self.show(Page::Saved, window, cx);
        }
    }
}
