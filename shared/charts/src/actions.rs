//! Atalhos de teclado do gráfico.

use gpui_kit::{App, KeyBinding, actions};
use hectare_session::{CopyPath, Deselect, EnterFolder, LeaveFolder};

actions!(
    chart,
    [
        /// Passa para o próximo item da mesma pasta.
        SelectNext,
        /// Passa para o item anterior da mesma pasta.
        SelectPrevious,
        /// Passa para o maior item dentro da pasta selecionada.
        SelectInside,
        /// Passa para a pasta que contém o item selecionado.
        SelectOutside,
    ]
);

pub(crate) const CONTEXT: &str = "Chart";

const COPY: &str = if cfg!(target_os = "macos") {
    "cmd-c"
} else {
    "ctrl-c"
};

/// Liga os atalhos. Cada tela com gráfico chama esta função no `bind_keys` dela.
pub fn bind_keys(cx: &mut App) {
    let chart = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("right", SelectNext, chart),
        KeyBinding::new("left", SelectPrevious, chart),
        KeyBinding::new("down", SelectInside, chart),
        KeyBinding::new("up", SelectOutside, chart),
        KeyBinding::new("enter", EnterFolder, chart),
        KeyBinding::new("backspace", LeaveFolder, chart),
        KeyBinding::new("alt-up", LeaveFolder, chart),
        KeyBinding::new("escape", Deselect, chart),
        KeyBinding::new(COPY, CopyPath, chart),
    ]);
}
