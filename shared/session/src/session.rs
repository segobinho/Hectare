//! Estado central, sem desenhar nada.

use crate::cleanup::CleanupList;
use gpui_kit::{Context, SharedString};
use hectare_core::{ByteSize, Direction, ItemPath, Preview, SortKey, Timestamp, Tree};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::Arc,
};

mod cleaning;
#[cfg(test)]
mod tests;

/// Disco ou pasta que foi escolhido para ler.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// Caminho no sistema.
    pub path: PathBuf,
    /// Nome mostrado, como "Disco C:".
    pub name: SharedString,
}

/// Espaço de um disco, como o sistema informa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiskSpace {
    /// Tamanho do disco.
    pub total: ByteSize,
    /// Espaço livre.
    pub free: ByteSize,
}

/// Número de uma leitura. Uma nova invalida os resultados das anteriores.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Reading(u64);

/// O que há para mostrar.
#[derive(Clone, Debug, Default)]
pub enum Content {
    /// Nada foi lido.
    #[default]
    Empty,
    /// A leitura ainda está em andamento.
    Live(Arc<Preview>),
    /// A leitura terminou ou foi cancelada.
    Ready(Arc<Tree>),
}

impl Content {
    /// Indica se é a mesma leitura, sem comparar os itens.
    #[must_use]
    pub fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Empty, Self::Empty) => true,
            (Self::Live(a), Self::Live(b)) => Arc::ptr_eq(a, b),
            (Self::Ready(a), Self::Ready(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// Ordem da tabela.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Sort {
    /// Coluna.
    pub key: SortKey,
    /// Sentido.
    pub direction: Direction,
}

impl Default for Sort {
    fn default() -> Self {
        Self::first(SortKey::Disk)
    }
}

impl Sort {
    /// Sentido mais útil no primeiro clique: nomes de A a Z, e o resto do maior
    /// para o menor.
    const fn first(key: SortKey) -> Self {
        let direction = match key {
            SortKey::Name => Direction::Ascending,
            _ => Direction::Descending,
        };
        Self { key, direction }
    }
}

/// O que está aberto. As telas observam a entidade e se redesenham quando ela
/// muda.
///
/// Pastas e seleção são guardadas pelo endereço, e não pela posição na árvore.
/// Assim, continuam valendo durante a leitura e depois de ler de novo.
#[derive(Debug, Default)]
pub struct Session {
    place: Option<Place>,
    disk: Option<DiskSpace>,
    content: Content,
    reading: u64,
    folder: ItemPath,
    selected: Option<ItemPath>,
    open: HashSet<ItemPath>,
    sort: Sort,
    cleanup: CleanupList,
    /// A leitura foi até o fim, e nenhuma outra começou depois dela.
    is_whole: bool,
    /// O disco do lugar aberto foi desconectado.
    is_disconnected: bool,
    /// Data da leitura salva que está aberta. Sem ela, o que está na tela veio
    /// do disco.
    taken: Option<Timestamp>,
}

impl Session {
    /// Começa uma leitura e devolve o número dela.
    ///
    /// Ler o mesmo lugar de novo mantém a pasta atual, a seleção, as pastas
    /// abertas e, até chegar o primeiro número novo, o que estava na tela.
    pub fn start(&mut self, place: Place, cx: &mut Context<'_, Self>) -> Reading {
        self.leave_other_place(&place);
        // Os números de outra data não podem passar por atuais.
        if self.taken.take().is_some() {
            self.content = Content::Live(Arc::default());
        }
        self.place = Some(place);
        self.reading += 1;
        self.is_whole = false;
        self.is_disconnected = false;
        cx.notify();
        Reading(self.reading)
    }

    /// Mostra uma leitura salva, feita em `taken`. Uma leitura em andamento perde
    /// a validade, e nada pode ser apagado a partir daqui.
    pub fn show_saved(
        &mut self,
        place: Place,
        tree: Arc<Tree>,
        taken: Timestamp,
        disk: Option<DiskSpace>,
        cx: &mut Context<'_, Self>,
    ) {
        self.leave_other_place(&place);
        self.cleanup.clear();
        self.place = Some(place);
        self.reading += 1;
        self.is_whole = false;
        self.is_disconnected = false;
        self.disk = disk;
        self.taken = Some(taken);
        self.selected.take_if(|item| tree.find(item).is_none());
        self.put(tree, cx);
    }

    /// Esquece o que valia só para o lugar aberto, se `place` for outro.
    fn leave_other_place(&mut self, place: &Place) {
        if self.place.as_ref().map(|open| &open.path) != Some(&place.path) {
            self.folder = ItemPath::root();
            self.selected = None;
            self.open.clear();
            self.cleanup.clear();
            self.content = Content::Live(Arc::default());
            self.disk = None;
        }
    }

    /// Informa o espaço do disco, se o lugar aberto for um disco inteiro.
    pub fn set_disk(&mut self, disk: Option<DiskSpace>, cx: &mut Context<'_, Self>) {
        if self.disk != disk {
            self.disk = disk;
            cx.notify();
        }
    }

    /// Troca o nome mostrado do lugar aberto, como ao mudar o idioma.
    pub fn rename(&mut self, name: SharedString, cx: &mut Context<'_, Self>) {
        if let Some(place) = &mut self.place
            && place.name != name
        {
            place.name = name;
            cx.notify();
        }
    }

    /// Mostra o que uma leitura encontrou até agora. O aviso de uma leitura
    /// antiga é descartado.
    pub fn show_preview(
        &mut self,
        reading: Reading,
        preview: Arc<Preview>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.is_current(reading) {
            self.content = Content::Live(preview);
            cx.notify();
        }
    }

    /// Mostra o resultado de uma leitura. O de uma leitura antiga é descartado.
    ///
    /// Se a pasta atual não existir mais, volta para a mais próxima que existe.
    pub fn show_tree(&mut self, reading: Reading, tree: Arc<Tree>, cx: &mut Context<'_, Self>) {
        if self.is_current(reading) {
            self.is_whole = true;
            self.put(tree, cx);
        }
    }

    /// Mostra o que uma leitura cancelada chegou a ler. Nada pode ser apagado a
    /// partir dela.
    pub fn show_cancelled(
        &mut self,
        reading: Reading,
        tree: Arc<Tree>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.is_current(reading) {
            self.is_whole = false;
            self.put(tree, cx);
        }
    }

    /// Troca a árvore `old` por `new`, porque algo mudou ou foi apagado no disco.
    /// O que está aberto continua como está.
    ///
    /// Se `old` já não está na tela, descarta `new` e devolve `false`.
    pub fn update_tree(
        &mut self,
        old: &Arc<Tree>,
        new: Arc<Tree>,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let is_shown = matches!(&self.content, Content::Ready(tree) if Arc::ptr_eq(tree, old));
        if is_shown {
            self.selected.take_if(|item| new.find(item).is_none());
            self.put(new, cx);
        }
        is_shown
    }

    /// Informa se o disco do lugar aberto está conectado. Sem ele, nada pode ser
    /// apagado.
    pub fn set_connected(&mut self, is_connected: bool, cx: &mut Context<'_, Self>) {
        if self.is_disconnected == is_connected {
            self.is_disconnected = !is_connected;
            cx.notify();
        }
    }

    fn put(&mut self, tree: Arc<Tree>, cx: &mut Context<'_, Self>) {
        while tree.find(&self.folder).is_none() {
            let Some(parent) = self.folder.parent() else {
                break;
            };
            self.folder = parent;
        }
        if !self.cleanup.is_empty() {
            let items: Vec<_> = self.cleanup.iter().map(|(item, _)| item.clone()).collect();
            let found = tree.find_all(&items);
            let found: HashSet<_> = found.iter().filter_map(|&id| tree.item_path(id)).collect();
            self.cleanup.retain(|item| found.contains(item));
        }
        self.content = Content::Ready(tree);
        cx.notify();
    }

    /// Fecha o que está aberto e invalida a leitura em andamento.
    pub fn close(&mut self, cx: &mut Context<'_, Self>) {
        *self = Self {
            reading: self.reading + 1,
            sort: self.sort,
            ..Self::default()
        };
        cx.notify();
    }

    /// Indica se os resultados desta leitura ainda interessam.
    #[must_use]
    pub const fn is_current(&self, reading: Reading) -> bool {
        self.reading == reading.0
    }

    /// O lugar aberto.
    #[must_use]
    pub const fn place(&self) -> Option<&Place> {
        self.place.as_ref()
    }

    /// Espaço do disco aberto. É `None` em uma pasta comum.
    #[must_use]
    pub const fn disk(&self) -> Option<DiskSpace> {
        self.disk
    }

    /// Quando foi feita a leitura salva que está aberta. É `None` se o que está
    /// na tela veio do disco.
    #[must_use]
    pub const fn taken(&self) -> Option<Timestamp> {
        self.taken
    }

    /// A árvore, se ela mostra o disco como está agora e foi lida até o fim. Só
    /// esta pode ser salva.
    #[must_use]
    pub const fn current_tree(&self) -> Option<&Arc<Tree>> {
        match &self.content {
            Content::Ready(tree) if self.is_whole && self.taken.is_none() => Some(tree),
            _ => None,
        }
    }

    /// O que há para mostrar.
    #[must_use]
    pub const fn content(&self) -> &Content {
        &self.content
    }

    /// Pasta atual.
    #[must_use]
    pub const fn folder(&self) -> &ItemPath {
        &self.folder
    }

    /// Item selecionado.
    #[must_use]
    pub const fn selected(&self) -> Option<&ItemPath> {
        self.selected.as_ref()
    }

    /// Pastas abertas na tabela.
    #[must_use]
    pub const fn open_folders(&self) -> &HashSet<ItemPath> {
        &self.open
    }

    /// Ordem da tabela.
    #[must_use]
    pub const fn sort(&self) -> Sort {
        self.sort
    }

    /// Pastas que aparecem na tela: a atual e as abertas dentro dela, com
    /// todas as do caminho também abertas.
    #[must_use]
    pub fn visible_folders(&self) -> Vec<ItemPath> {
        let mut folders: Vec<_> = self
            .open
            .iter()
            .filter(|path| **path != self.folder && self.is_reachable(path))
            .cloned()
            .collect();
        folders.push(self.folder.clone());
        // Em ordem, a pasta-mãe vem antes, e a lista não muda à toa.
        folders.sort();
        folders
    }

    /// Entra em uma pasta. Se ela contém a seleção, o item continua
    /// selecionado. Ao subir, a pasta de onde se veio fica selecionada.
    pub fn enter(&mut self, folder: ItemPath, cx: &mut Context<'_, Self>) {
        if folder == self.folder {
            return;
        }
        if self.folder.is_within(&folder) {
            let mut came_from = self.folder.clone();
            while let Some(parent) = came_from.parent() {
                if parent == folder {
                    break;
                }
                came_from = parent;
            }
            self.selected = Some(came_from);
        } else if !self.is_inside(self.selected.as_ref(), &folder) {
            self.selected = None;
        }
        self.folder = folder;
        cx.notify();
    }

    /// Volta para a pasta de cima. Devolve `false` se já está na raiz.
    pub fn go_up(&mut self, cx: &mut Context<'_, Self>) -> bool {
        let Some(parent) = self.folder.parent() else {
            return false;
        };
        self.enter(parent, cx);
        true
    }

    /// Seleciona um item, ou nenhum. As pastas acima dele são abertas, para que
    /// ele apareça na tabela.
    pub fn select(&mut self, item: Option<ItemPath>, cx: &mut Context<'_, Self>) {
        if item == self.selected {
            return;
        }
        if let Some(item) = &item
            && item.is_within(&self.folder)
        {
            let mut above = item.parent();
            while let Some(folder) = above {
                if folder == self.folder {
                    break;
                }
                above = folder.parent();
                self.open.insert(folder);
            }
        }
        self.selected = item;
        cx.notify();
    }

    /// Abre ou fecha uma pasta na tabela.
    ///
    /// Fechar a pasta que contém a seleção passa a seleção para ela.
    pub fn set_open(&mut self, folder: ItemPath, open: bool, cx: &mut Context<'_, Self>) {
        let changed = if open {
            self.open.insert(folder)
        } else {
            let changed = self.open.remove(&folder);
            if self.is_inside(self.selected.as_ref(), &folder) {
                self.selected = Some(folder);
            }
            changed
        };
        if changed {
            cx.notify();
        }
    }

    /// Ordena por uma coluna. Escolher a mesma inverte o sentido.
    pub fn sort_by(&mut self, key: SortKey, cx: &mut Context<'_, Self>) {
        self.sort = if self.sort.key == key {
            Sort {
                key,
                direction: match self.sort.direction {
                    Direction::Ascending => Direction::Descending,
                    Direction::Descending => Direction::Ascending,
                },
            }
        } else {
            Sort::first(key)
        };
        cx.notify();
    }

    /// Caminho completo de um item, para mostrar ou copiar.
    ///
    /// Um nome que não é texto válido aparece com o sinal de caractere
    /// desconhecido.
    #[must_use]
    pub fn full_path(&self, item: &ItemPath) -> Option<String> {
        Some(self.system_path(item)?.display().to_string())
    }

    /// Caminho de um item, para mostrar a outro programa. Não serve para apagar:
    /// um nome que não é texto válido vem trocado.
    #[must_use]
    pub fn system_path(&self, item: &ItemPath) -> Option<PathBuf> {
        let place = self.place.as_ref()?;
        Some(join(&place.path, item))
    }

    fn is_inside(&self, item: Option<&ItemPath>, folder: &ItemPath) -> bool {
        item.is_some_and(|item| item != folder && item.is_within(folder))
    }

    /// Indica se a pasta está aberta à vista, sem uma fechada no caminho.
    fn is_reachable(&self, path: &ItemPath) -> bool {
        let mut current = path.clone();
        loop {
            let Some(parent) = current.parent() else {
                return false;
            };
            if parent == self.folder {
                return true;
            }
            if !self.open.contains(&parent) {
                return false;
            }
            current = parent;
        }
    }
}

fn join(root: &Path, item: &ItemPath) -> PathBuf {
    let mut path = root.to_owned();
    path.extend(
        item.names()
            .map(|name| PathBuf::from(String::from_utf8_lossy(name).into_owned())),
    );
    path
}
