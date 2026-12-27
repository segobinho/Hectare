//! Pedidos para a janela e atalhos de teclado da lista.

use gpui_kit::{App, KeyBinding, actions};
use hectare_session::{CopyPath, EnterFolder, LeaveFolder};

actions!(
    compare,
    [
        /// Lê o disco e compara com a leitura salva que está aberta.
        CompareWithNow,
        /// Troca a leitura salva que está aberta pelo que há no disco.
        ReadNow,
    ]
);

pub(crate) const LIST: &str = "ChangeList";

/// Liga os atalhos. É chamada uma vez, depois de `gpui_kit::init`.
pub fn bind_keys(cx: &mut App) {
    let copy = if cfg!(target_os = "macos") {
        "cmd-c"
    } else {
        "ctrl-c"
    };
    let list = Some("ChangeList > DataTable");
    cx.bind_keys([
        KeyBinding::new("enter", EnterFolder, list),
        KeyBinding::new("backspace", LeaveFolder, list),
        KeyBinding::new("alt-up", LeaveFolder, list),
        KeyBinding::new(copy, CopyPath, list),
    ]);
    hectare_charts::bind_keys(cx);
}
