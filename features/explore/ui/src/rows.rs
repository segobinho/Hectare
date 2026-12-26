//! Linhas da tabela, montadas fora da thread da tela.

use hectare_core::{
    ByteSize, EntryKind, ItemPath, NodeId, Preview, PreviewItem, SortKey, Timestamp, Tree,
    compare_names,
};
use hectare_session::{Content, Sort};
use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
    sync::Arc,
};

#[cfg(test)]
mod tests;

/// O que define a tabela inteira. Se nada disto mudar, as linhas são as mesmas.
#[derive(Clone, Debug)]
pub(crate) struct Request {
    pub content: Content,
    pub folder: ItemPath,
    pub open: HashSet<ItemPath>,
    pub sort: Sort,
}

impl Request {
    pub fn is_same(&self, other: &Self) -> bool {
        let content = match (&self.content, &other.content) {
            (Content::Empty, Content::Empty) => true,
            (Content::Live(a), Content::Live(b)) => Arc::ptr_eq(a, b),
            (Content::Ready(a), Content::Ready(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        content && self.folder == other.folder && self.sort == other.sort && self.open == other.open
    }
}

/// Linhas prontas e o que elas têm em comum.
#[derive(Clone, Debug, Default)]
pub(crate) struct Rows {
    source: Source,
    /// Total da pasta atual, base da porcentagem.
    pub total: ByteSize,
    /// Maior item da pasta atual, base da barra.
    pub largest: ByteSize,
    order: Order,
}

#[derive(Clone, Debug, Default)]
enum Source {
    #[default]
    Empty,
    Live(Arc<[LiveRow]>),
    Ready(Arc<Tree>, Arc<[Row]>),
}

/// Uma linha da árvore pronta. São 8 bytes, para que uma pasta com milhões de
/// itens caiba sem pesar.
#[derive(Clone, Copy, Debug)]
struct Row {
    id: NodeId,
    depth: u16,
    is_open: bool,
}

#[derive(Clone, Debug)]
struct LiveRow {
    depth: u16,
    is_open: bool,
    path: ItemPath,
    content: LiveContent,
}

#[derive(Clone, Debug)]
enum LiveContent {
    Item(PreviewItem),
    /// Itens que ficaram de fora do retrato.
    Hidden(usize),
}

/// Conteúdo já ordenado de cada pasta. Abrir uma pasta pequena não ordena de
/// novo a grande que está em volta.
#[derive(Clone, Debug, Default)]
struct Order {
    of: Option<(Arc<Tree>, Sort)>,
    folders: HashMap<NodeId, Arc<[NodeId]>>,
}

/// O que uma linha mostra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RowView<'a> {
    pub depth: u16,
    pub content: RowContent<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowContent<'a> {
    Item(ItemView<'a>),
    /// Quantos itens só aparecem no fim da leitura.
    Hidden(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ItemView<'a> {
    pub name: &'a [u8],
    pub is_folder: bool,
    pub is_open: bool,
    pub is_ignored: bool,
    pub disk: ByteSize,
    /// Arquivos e pastas dentro do item.
    pub items: u64,
    pub modified: Option<Timestamp>,
}

impl Rows {
    /// Monta as linhas. `previous` empresta as ordens já calculadas.
    pub fn build(request: &Request, previous: &Self) -> Self {
        match &request.content {
            Content::Empty => Self::default(),
            Content::Live(preview) => Self::live(preview, request),
            Content::Ready(tree) => Self::ready(tree, request, previous),
        }
    }

    pub fn len(&self) -> usize {
        match &self.source {
            Source::Empty => 0,
            Source::Live(rows) => rows.len(),
            Source::Ready(_, rows) => rows.len(),
        }
    }

    pub fn get(&self, index: usize) -> Option<RowView<'_>> {
        match &self.source {
            Source::Empty => None,
            Source::Live(rows) => rows.get(index).map(LiveRow::view),
            Source::Ready(tree, rows) => {
                let row = rows.get(index)?;
                let entry = tree.get(row.id)?;
                Some(RowView {
                    depth: row.depth,
                    content: RowContent::Item(ItemView {
                        name: entry.name(),
                        is_folder: entry.kind() == EntryKind::Dir,
                        is_open: row.is_open,
                        is_ignored: entry.is_ignored(),
                        disk: entry.disk(),
                        items: u64::from(entry.file_count()) + u64::from(entry.dir_count()),
                        modified: entry.modified(),
                    }),
                })
            }
        }
    }

    /// Endereço do item de uma linha.
    pub fn path(&self, index: usize) -> Option<ItemPath> {
        match &self.source {
            Source::Empty => None,
            Source::Live(rows) => {
                let row = rows.get(index)?;
                matches!(row.content, LiveContent::Item(_)).then(|| row.path.clone())
            }
            Source::Ready(tree, rows) => tree.item_path(rows.get(index)?.id),
        }
    }

    /// Linha de um item, se ele estiver à vista.
    pub fn position(&self, path: &ItemPath) -> Option<usize> {
        match &self.source {
            Source::Empty => None,
            Source::Live(rows) => rows
                .iter()
                .position(|row| matches!(row.content, LiveContent::Item(_)) && row.path == *path),
            Source::Ready(tree, rows) => {
                let id = tree.find(path)?;
                rows.iter().position(|row| row.id == id)
            }
        }
    }

    /// Linha da pasta que contém a linha `index`.
    pub fn parent(&self, index: usize) -> Option<usize> {
        let depth = self.depth(index)?;
        (0..index)
            .rev()
            .find(|&above| self.depth(above).is_some_and(|above| above < depth))
    }

    fn depth(&self, index: usize) -> Option<u16> {
        match &self.source {
            Source::Empty => None,
            Source::Live(rows) => rows.get(index).map(|row| row.depth),
            Source::Ready(_, rows) => rows.get(index).map(|row| row.depth),
        }
    }

    fn ready(tree: &Arc<Tree>, request: &Request, previous: &Self) -> Self {
        let Some(folder) = tree.find(&request.folder) else {
            return Self::default();
        };
        let open: HashSet<NodeId> = request
            .open
            .iter()
            .filter(|path| path.is_within(&request.folder))
            .filter_map(|path| tree.find(path))
            .collect();
        let mut order = previous.order.clone();
        order.reset_for(tree, request.sort);

        let mut rows = Vec::new();
        // Uma pilha própria: a árvore pode ter milhares de níveis.
        let mut pending = vec![(order.children(folder), 0)];
        while let Some((children, next)) = pending.last_mut() {
            let Some(&id) = children.get(*next) else {
                pending.pop();
                continue;
            };
            *next += 1;
            let depth = u16::try_from(pending.len() - 1).unwrap_or(u16::MAX);
            let is_open = open.contains(&id);
            rows.push(Row { id, depth, is_open });
            if is_open {
                pending.push((order.children(id), 0));
            }
        }
        let largest = tree.children(folder).map(|entry| entry.disk()).max();
        Self {
            source: Source::Ready(tree.clone(), rows.into()),
            total: tree
                .get(folder)
                .map(|entry| entry.disk())
                .unwrap_or_default(),
            largest: largest.unwrap_or_default(),
            order,
        }
    }

    fn live(preview: &Preview, request: &Request) -> Self {
        let folders: HashMap<_, _> = preview
            .folders
            .iter()
            .map(|folder| (&folder.path, folder))
            .collect();
        let Some(current) = folders.get(&request.folder) else {
            return Self::default();
        };
        let mut rows = Vec::new();
        let mut pending = vec![(*current, sorted(&current.items, request.sort), 0)];
        while let Some((folder, items, next)) = pending.last_mut() {
            let folder = *folder;
            let item = items.get(*next).copied();
            *next += 1;
            let depth = u16::try_from(pending.len() - 1).unwrap_or(u16::MAX);
            let Some(item) = item else {
                pending.pop();
                if folder.hidden > 0 {
                    rows.push(LiveRow {
                        depth,
                        is_open: false,
                        path: folder.path.clone(),
                        content: LiveContent::Hidden(folder.hidden),
                    });
                }
                continue;
            };
            let path = folder.path.child(&item.name);
            let is_open = item.kind == EntryKind::Dir && request.open.contains(&path);
            // Uma pasta recém-aberta só chega no próximo retrato.
            let inside = is_open.then(|| folders.get(&path)).flatten();
            rows.push(LiveRow {
                depth,
                is_open,
                path,
                content: LiveContent::Item(item.clone()),
            });
            if let Some(&inside) = inside {
                pending.push((inside, sorted(&inside.items, request.sort), 0));
            }
        }
        Self {
            source: Source::Live(rows.into()),
            total: current.disk,
            largest: current
                .items
                .iter()
                .map(|item| item.disk)
                .max()
                .unwrap_or_default(),
            order: Order::default(),
        }
    }
}

impl LiveRow {
    fn view(&self) -> RowView<'_> {
        let content = match &self.content {
            LiveContent::Hidden(count) => RowContent::Hidden(*count),
            LiveContent::Item(item) => RowContent::Item(ItemView {
                name: &item.name,
                is_folder: item.kind == EntryKind::Dir,
                is_open: self.is_open,
                is_ignored: item.ignored,
                disk: item.disk,
                items: items(item),
                modified: item.modified,
            }),
        };
        RowView {
            depth: self.depth,
            content,
        }
    }
}

impl Order {
    fn reset_for(&mut self, tree: &Arc<Tree>, sort: Sort) {
        let is_same = self
            .of
            .as_ref()
            .is_some_and(|(old, old_sort)| Arc::ptr_eq(old, tree) && *old_sort == sort);
        if !is_same {
            *self = Self {
                of: Some((tree.clone(), sort)),
                folders: HashMap::new(),
            };
        }
    }

    fn children(&mut self, folder: NodeId) -> Arc<[NodeId]> {
        let Some((tree, sort)) = &self.of else {
            return Arc::default();
        };
        self.folders
            .entry(folder)
            .or_insert_with(|| {
                tree.sorted_children(folder, sort.key, sort.direction)
                    .iter()
                    .map(|entry| entry.id())
                    .collect()
            })
            .clone()
    }
}

fn items(item: &PreviewItem) -> u64 {
    u64::from(item.files) + u64::from(item.dirs)
}

/// Mesma ordem de [`Tree::sorted_children`], para que a tabela não pule quando
/// a leitura termina.
fn sorted(list: &[PreviewItem], sort: Sort) -> Vec<&PreviewItem> {
    let mut sorted: Vec<_> = list.iter().collect();
    sorted.sort_by(|a, b| {
        let order = match sort.key {
            SortKey::Name => compare_names(&a.name, &b.name),
            SortKey::Modified => a.modified.cmp(&b.modified),
            SortKey::Items => items(a).cmp(&items(b)),
            SortKey::Disk | SortKey::Logical => a.disk.cmp(&b.disk),
        };
        let order = match sort.direction {
            hectare_core::Direction::Ascending => order,
            hectare_core::Direction::Descending => Ordering::reverse(order),
        };
        order.then_with(|| a.name.cmp(&b.name))
    });
    sorted
}
