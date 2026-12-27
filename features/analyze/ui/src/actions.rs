//! Atalhos de teclado das telas de análise.

use gpui_kit::{App, KeyBinding, actions};
use hectare_session::ToggleSelected;

actions!(
    analyze,
    [
        /// Vai do nome para os resultados.
        GoToResults,
        /// Limpa o nome procurado.
        ClearName,
        /// Mostra o arquivo selecionado na tela Explorar.
        ShowSelected,
        /// Copia o caminho do arquivo selecionado.
        CopyPath,
    ]
);

pub(crate) const LIST: &str = "FileList";
pub(crate) const SEARCH: &str = "SearchPage";

/// Liga os atalhos. É chamada uma vez, depois de `gpui_kit::init`, porque
/// substitui teclas do campo de texto e da tabela prontos.
pub fn bind_keys(cx: &mut App) {
    let copy = if cfg!(target_os = "macos") {
        "cmd-c"
    } else {
        "ctrl-c"
    };
    let (name, list) = (Some("SearchPage > Input"), Some("FileList > DataTable"));
    cx.bind_keys([
        KeyBinding::new("down", GoToResults, name),
        KeyBinding::new("escape", ClearName, name),
        KeyBinding::new("escape", ClearName, Some("SearchPage > DataTable")),
        KeyBinding::new("enter", ShowSelected, list),
        KeyBinding::new(copy, CopyPath, list),
        KeyBinding::new("delete", ToggleSelected, list),
    ]);
}
