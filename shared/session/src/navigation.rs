//! Pedidos que a tabela e os gráficos têm em comum.

use crate::Session;
use gpui_kit::{App, ClipboardItem, Entity, actions};
use hectare_core::ItemPath;

actions!(
    session,
    [
        /// Entra na pasta selecionada.
        EnterFolder,
        /// Volta para a pasta de cima.
        LeaveFolder,
        /// Tira a seleção.
        Deselect,
        /// Copia o caminho do item selecionado.
        CopyPath,
        /// Mostra as leituras salvas neste computador.
        ShowReadings,
    ]
);

/// Copia o caminho completo de um item.
pub fn copy_path(session: &Entity<Session>, path: &ItemPath, cx: &mut App) {
    if let Some(path) = session.read(cx).full_path(path) {
        cx.write_to_clipboard(ClipboardItem::new_string(path));
    }
}
