//! Menu do botão direito, igual na tabela e no gráfico.

use crate::actions::{CopyPath, EnterFolder, SearchFolder};
use gpui_kit::{
    App, ClipboardItem, Entity,
    assets::IconName,
    component::{
        Icon,
        menu::{PopupMenu, PopupMenuItem},
    },
    prelude::FluentBuilder as _,
};
use hectare_core::ItemPath;
use hectare_session::Session;
use rust_i18n::t;

/// Copia o caminho completo de um item.
pub(crate) fn copy_path(session: &Entity<Session>, path: &ItemPath, cx: &mut App) {
    if let Some(path) = session.read(cx).full_path(path) {
        cx.write_to_clipboard(ClipboardItem::new_string(path));
    }
}

/// Põe em `menu` o que dá para fazer com um item.
pub(crate) fn item_menu(
    menu: PopupMenu,
    session: &Entity<Session>,
    path: ItemPath,
    can_enter: bool,
) -> PopupMenu {
    menu.when(can_enter, |menu| {
        let (session, folder) = (session.clone(), path.clone());
        menu.item(
            PopupMenuItem::new(t!("menu.enter"))
                .icon(Icon::new(IconName::FolderOpen))
                .action(Box::new(EnterFolder))
                .on_click(move |_, _, cx| {
                    session.update(cx, |session, cx| session.enter(folder.clone(), cx));
                }),
        )
        .item({
            let search = SearchFolder(path.clone());
            PopupMenuItem::new(t!("menu.search"))
                .icon(Icon::new(IconName::Search))
                .on_click(move |_, window, cx| {
                    window.dispatch_action(Box::new(search.clone()), cx);
                })
        })
    })
    .item({
        let session = session.clone();
        PopupMenuItem::new(t!("menu.copy_path"))
            .icon(Icon::new(IconName::Copy))
            .action(Box::new(CopyPath))
            .on_click(move |_, _, cx| copy_path(&session, &path, cx))
    })
}
