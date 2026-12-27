//! A comparação e as listas tiradas dela, feitas fora da thread da tela.

use crate::shelf::{Current, load};
use hectare_core::{EntryKind, ItemPath, NodeId, Tree};
use hectare_snapshot::{Case, Change, Comparison, Info, Pair, ReadError, Row};
use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
};

/// Como o que mudou é mostrado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// O que há na pasta aberta.
    #[default]
    Folders,
    /// Arquivo por arquivo.
    Files,
    /// O tamanho de agora, com a cor do que mudou.
    Treemap,
}

/// Mudanças que a lista de arquivos pode mostrar.
pub(crate) const KINDS: [Change; 4] = [Change::New, Change::Grew, Change::Shrank, Change::Gone];

/// De onde vem um dos lados da comparação.
#[derive(Clone)]
pub(crate) enum Source {
    Saved(PathBuf),
    Now(Current),
}

impl Source {
    fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Saved(a), Self::Saved(b)) => a == b,
            (Self::Now(a), Self::Now(b)) => Arc::ptr_eq(&a.tree, &b.tree),
            _ => false,
        }
    }

    pub(crate) const fn is_now(&self) -> bool {
        matches!(self, Self::Now(_))
    }
}

/// O que a tela precisa.
#[derive(Clone)]
pub(crate) struct Wanted {
    pub before: Source,
    pub after: Source,
    pub view: View,
    pub folder: ItemPath,
    /// Quais das [`KINDS`] entram na lista de arquivos.
    pub kinds: [bool; 4],
}

impl Wanted {
    pub(crate) fn has_same_sides(&self, other: &Self) -> bool {
        self.before.is_same(&other.before) && self.after.is_same(&other.after)
    }

    /// Indica se os lados são os mesmos, mesmo que o disco tenha mudado.
    pub(crate) fn has_same_choice(&self, other: &Self) -> bool {
        let is_same = |a: &Source, b: &Source| a.is_same(b) || (a.is_now() && b.is_now());
        is_same(&self.before, &other.before) && is_same(&self.after, &other.after)
    }

    pub(crate) fn is_same(&self, other: &Self) -> bool {
        self.has_same_sides(other)
            && self.view == other.view
            && self.folder == other.folder
            && self.kinds == other.kinds
    }
}

/// Um dos lados, já na memória.
#[derive(Clone)]
pub(crate) struct Side {
    source: Source,
    pub info: Info,
    pub tree: Arc<Tree>,
}

/// Duas leituras comparadas.
pub(crate) struct Compared {
    pub before: Side,
    pub after: Side,
    pub comparison: Comparison,
}

impl Compared {
    /// A pasta aberta nas duas leituras. Se ela não existe mais, a mais próxima
    /// que existe.
    fn folder(&self, wanted: &ItemPath) -> (ItemPath, Pair) {
        let mut folder = wanted.clone();
        loop {
            if let Some(row) = self.row(&folder) {
                return (folder, row.item);
            }
            match folder.parent() {
                Some(parent) => folder = parent,
                None => return (ItemPath::root(), self.comparison.root().item),
            }
        }
    }

    /// O que houve com um item da leitura nova.
    pub(crate) fn row(&self, path: &ItemPath) -> Option<Row> {
        Some(self.comparison.of(self.after.tree.find(path)?))
    }

    pub(crate) fn is_now(&self) -> bool {
        self.after.source.is_now()
    }

    /// Endereço de um item na leitura mais nova em que ele existe.
    pub(crate) fn path(&self, item: Pair) -> Option<ItemPath> {
        let (tree, id) = self.comparison.place(item)?;
        tree.item_path(id)
    }

    pub(crate) fn is_folder(&self, item: Pair) -> bool {
        let entry = self.comparison.entry(item);
        entry.is_some_and(|entry| entry.kind() == EntryKind::Dir)
    }
}

/// O que está na tela.
#[derive(Clone)]
pub(crate) struct Shown {
    pub wanted: Wanted,
    pub compared: Arc<Compared>,
    pub folder: ItemPath,
    pub item: Pair,
    /// Itens da pasta, ou os arquivos dela que mudaram.
    pub rows: Arc<[Row]>,
    /// Bytes dos arquivos da pasta que sumiram.
    pub gone: u64,
}

/// Por que não há comparação.
#[derive(Debug)]
pub(crate) enum Failure {
    Cancelled,
    Read(ReadError),
    /// As leituras são de pastas diferentes.
    OtherPlace,
}

impl From<ReadError> for Failure {
    fn from(error: ReadError) -> Self {
        match error {
            ReadError::Cancelled => Self::Cancelled,
            error => Self::Read(error),
        }
    }
}

/// Faz o que falta para mostrar `wanted`, aproveitando o que `previous` já tem.
pub(crate) fn work_out(
    wanted: Wanted,
    previous: Option<&Shown>,
    cancel: &AtomicBool,
) -> Result<Shown, Failure> {
    let previous = previous.map(|shown| &shown.compared);
    let compared = match previous {
        Some(compared)
            if compared.before.source.is_same(&wanted.before)
                && compared.after.source.is_same(&wanted.after) =>
        {
            compared.clone()
        }
        _ => Arc::new(compare(
            &wanted,
            previous.map(|compared| &**compared),
            cancel,
        )?),
    };
    let (folder, item) = compared.folder(&wanted.folder);
    let changed = || {
        let files = compared.comparison.files().iter().copied();
        files.filter(|row| is_inside(&compared, row.item, item))
    };
    let mut gone = 0;
    let rows = match wanted.view {
        View::Folders => compared.comparison.children(item),
        View::Files => changed()
            .filter(|row| {
                let kind = KINDS.iter().position(|kind| *kind == row.change);
                kind.is_some_and(|kind| wanted.kinds[kind])
            })
            .collect(),
        View::Treemap => {
            let lost = changed().filter(|row| row.change == Change::Gone);
            gone = lost.map(|row| row.difference.unsigned_abs()).sum();
            changed().collect()
        }
    };
    Ok(Shown {
        rows: rows.into(),
        wanted,
        compared,
        folder,
        item,
        gone,
    })
}

fn compare(
    wanted: &Wanted,
    previous: Option<&Compared>,
    cancel: &AtomicBool,
) -> Result<Compared, Failure> {
    let side = |source: &Source| -> Result<Side, Failure> {
        let known = previous.into_iter();
        let mut known = known.flat_map(|compared| [&compared.before, &compared.after]);
        if let Some(side) = known.find(|side| side.source.is_same(source)) {
            return Ok(side.clone());
        }
        let (info, tree) = match source {
            Source::Saved(path) => {
                let (saved, tree) = load(path.clone(), cancel)?;
                (saved.info, tree)
            }
            Source::Now(now) => (Info::of(&now.tree, now.details()), now.tree.clone()),
        };
        Ok(Side {
            source: source.clone(),
            info,
            tree,
        })
    };
    let (before, after) = (side(&wanted.before)?, side(&wanted.after)?);
    // O arquivo pode ter sido trocado depois de entrar na lista.
    if !before.info.is_same_place(&after.info) {
        return Err(Failure::OtherPlace);
    }
    let case = Case::of(&after.info.root);
    let comparison = Comparison::new(before.tree.clone(), after.tree.clone(), case, cancel);
    Ok(Compared {
        comparison: comparison.ok_or(Failure::Cancelled)?,
        before,
        after,
    })
}

/// Indica se um item está em uma pasta, em uma das leituras.
fn is_inside(compared: &Compared, item: Pair, folder: Pair) -> bool {
    let is_below = |tree: &Tree, item: Option<NodeId>, folder: Option<NodeId>| {
        let Some(folder) = folder else {
            return false;
        };
        let mut current = item;
        while let Some(id) = current {
            if id == folder {
                return true;
            }
            current = tree.get(id).and_then(|entry| entry.parent());
        }
        false
    };
    is_below(&compared.after.tree, item.after, folder.after)
        || is_below(&compared.before.tree, item.before, folder.before)
}
