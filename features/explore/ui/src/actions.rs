//! Atalhos de teclado da tabela e do gráfico.

use gpui_kit::{Action, App, KeyBinding, actions};
use hectare_core::ItemPath;
use hectare_session::ToggleSelected;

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
        /// Passa para o próximo item da mesma pasta, no gráfico.
        SelectNext,
        /// Passa para o item anterior da mesma pasta, no gráfico.
        SelectPrevious,
        /// Passa para o maior item dentro da pasta selecionada, no gráfico.
        SelectInside,
        /// Passa para a pasta que contém o item selecionado, no gráfico.
        SelectOutside,
        /// Tira a seleção.
        Deselect,
        /// Copia o caminho do item selecionado.
        CopyPath,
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
pub(crate) const CHART: &str = "Chart";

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
        KeyBinding::new("delete", ToggleSelected, inside),
        KeyBinding::new("right", SelectNext, Some(CHART)),
        KeyBinding::new("left", SelectPrevious, Some(CHART)),
        KeyBinding::new("down", SelectInside, Some(CHART)),
        KeyBinding::new("up", SelectOutside, Some(CHART)),
        KeyBinding::new("enter", EnterFolder, Some(CHART)),
        KeyBinding::new("backspace", LeaveFolder, Some(CHART)),
        KeyBinding::new("alt-up", LeaveFolder, Some(CHART)),
        KeyBinding::new("escape", Deselect, Some(CHART)),
        KeyBinding::new(COPY, CopyPath, Some(CHART)),
        KeyBinding::new("delete", ToggleSelected, Some(CHART)),
    ]);
}
