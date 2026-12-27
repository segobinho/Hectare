//! Menu do botão direito, igual na lista e no gráfico.

use gpui_kit::{
    App, Entity,
    assets::IconName,
    component::{
        Icon,
        menu::{PopupMenu, PopupMenuItem},
    },
    prelude::FluentBuilder as _,
};
use hectare_core::ItemPath;
use hectare_session::{CopyPath, EnterFolder, RevealItem, Session, copy_path};
use rust_i18n::t;

/// Põe em `menu` o que dá para fazer com um item.
pub(crate) fn item_menu(
    menu: PopupMenu,
    session: &Entity<Session>,
    path: ItemPath,
    can_enter: bool,
    _: &App,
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
    })
    .item({
        let reveal = RevealItem(path.clone());
        PopupMenuItem::new(t!("menu.reveal"))
            .icon(Icon::new(IconName::ExternalLink))
            .on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(reveal.clone()), cx);
            })
    })
    .item(copy_item(session, path))
}

/// Copia o caminho. É o que sobra para um item que não existe mais.
pub(super) fn copy_item(session: &Entity<Session>, path: ItemPath) -> PopupMenuItem {
    let session = session.clone();
    PopupMenuItem::new(t!("menu.copy_path"))
        .icon(Icon::new(IconName::Copy))
        .action(Box::new(CopyPath))
        .on_click(move |_, _, cx| copy_path(&session, &path, cx))
}
