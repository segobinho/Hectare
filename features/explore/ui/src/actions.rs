//! Atalhos de teclado da tabela.

use gpui_kit::{App, KeyBinding, actions};

actions!(
    explore,
    [
        /// Entra na pasta selecionada.
        EnterFolder,
        /// Volta para a pasta de cima.
        LeaveFolder,
        /// Abre a pasta selecionada ou passa para o primeiro item dela.
        Expand,
        /// Fecha a pasta selecionada ou passa para a pasta que contém o item.
        Collapse,
        /// Tira a seleção.
        Deselect,
        /// Copia o caminho do item selecionado.
        CopyPath,
    ]
);

pub(crate) const CONTEXT: &str = "FileTable";

const COPY: &str = if cfg!(target_os = "macos") {
    "cmd-c"
} else {
    "ctrl-c"
};

/// Liga os atalhos. É chamada uma vez, depois de `gpui_kit::init`, porque
/// substitui as setas da tabela pronta, que andam entre colunas.
pub fn bind_keys(cx: &mut App) {
    let inside = Some("FileTable > DataTable");
    cx.bind_keys([
        KeyBinding::new("enter", EnterFolder, inside),
        KeyBinding::new("backspace", LeaveFolder, inside),
        KeyBinding::new("alt-up", LeaveFolder, inside),
        KeyBinding::new("right", Expand, inside),
        KeyBinding::new("left", Collapse, inside),
        KeyBinding::new("escape", Deselect, inside),
        KeyBinding::new(COPY, CopyPath, inside),
    ]);
}
