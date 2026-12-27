//! Atalhos de teclado da tabela.

use gpui_kit::{Action, App, KeyBinding, actions};
use hectare_core::ItemPath;
use hectare_session::{CopyPath, Deselect, EnterFolder, LeaveFolder, ToggleSelected};

actions!(
    explore,
    [
        /// Abre a pasta selecionada ou passa para o primeiro item dela.
        Expand,
        /// Fecha a pasta selecionada ou passa para a pasta que contém o item.
        Collapse,
    ]
);

/// Pedido para procurar arquivos dentro de uma pasta. Quem atende é a janela,
/// porque a busca é de outra fatia.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = explore, no_json)]
pub struct SearchFolder(pub ItemPath);

/// Pedido para ler do disco uma pasta que já está na tela. Quem atende é a
/// janela, porque a leitura é de outra fatia.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = explore, no_json)]
pub struct ReadFolder(pub ItemPath);

pub(crate) const CONTEXT: &str = "FileTable";
pub(crate) const SCREEN: &str = "Explorer";

const COPY: &str = if cfg!(target_os = "macos") {
    "cmd-c"
} else {
    "ctrl-c"
};

/// Liga os atalhos. É chamada uma vez, depois de `gpui_kit::init`, porque
/// substitui as setas da tabela pronta, que andam entre colunas.
pub fn bind_keys(cx: &mut App) {
    hectare_charts::bind_keys(cx);
    let inside = Some("FileTable > DataTable");
    cx.bind_keys([
        KeyBinding::new("enter", EnterFolder, inside),
        KeyBinding::new("backspace", LeaveFolder, inside),
        KeyBinding::new("alt-up", LeaveFolder, inside),
        KeyBinding::new("right", Expand, inside),
        KeyBinding::new("left", Collapse, inside),
        KeyBinding::new("escape", Deselect, inside),
        KeyBinding::new(COPY, CopyPath, inside),
        KeyBinding::new("delete", ToggleSelected, inside),
        KeyBinding::new("delete", ToggleSelected, Some("Explorer > Chart")),
    ]);
}
