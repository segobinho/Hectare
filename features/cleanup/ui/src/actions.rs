//! Atalhos da lista de limpeza.

use gpui_kit::{App, KeyBinding, actions};

actions!(
    cleanup_page,
    [
        /// Marca ou desmarca o item selecionado.
        ToggleCheck,
        /// Tira o item selecionado da lista.
        RemoveFromList,
    ]
);

pub(crate) const LIST: &str = "CleanupList";

/// Liga os atalhos. É chamada uma vez, depois de `gpui_kit::init`.
pub fn bind_keys(cx: &mut App) {
    let list = Some("CleanupList > DataTable");
    cx.bind_keys([
        KeyBinding::new("space", ToggleCheck, list),
        KeyBinding::new("delete", RemoveFromList, list),
    ]);
}
