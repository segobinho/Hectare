use crate::sys::is_plain_name;
use hectare_core::{ByteSize, EntryKind, ItemPath, NodeId, Timestamp, Tree};
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

/// Um item que a pessoa quer apagar, como a leitura o viu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub(crate) item: ItemPath,
    pub(crate) root: PathBuf,
    /// Caminho a partir da raiz. É `None` se algum nome não pode ser escrito
    /// neste sistema.
    pub(crate) inside: Option<PathBuf>,
    pub(crate) kind: EntryKind,
    /// É `None` quando o tamanho foi contado em outro nome do arquivo.
    pub(crate) size: Option<ByteSize>,
    pub(crate) modified: Option<Timestamp>,
    pub(crate) files: u64,
    /// Quantos nomes a leitura achou para o arquivo.
    pub(crate) names: u64,
}

impl Target {
    /// Descreve itens da árvore lida em `root`. Os que não existem nela ficam
    /// de fora.
    #[must_use]
    pub fn all(tree: &Tree, root: &Path, items: &[NodeId]) -> Vec<Self> {
        let names = tree.name_counts(items);
        let describe = |&id: &NodeId| {
            let entry = tree.get(id)?;
            let item = tree.item_path(id)?;
            Some(Self {
                root: root.to_owned(),
                inside: system_names(&item),
                item,
                kind: entry.kind(),
                size: (!entry.is_shared()).then(|| entry.logical()),
                modified: entry.modified(),
                files: u64::from(entry.file_count()),
                names: names.get(&id).map_or(1, |&count| count as u64),
            })
        };
        items.iter().filter_map(describe).collect()
    }
}

/// Os nomes a partir da raiz, sem trocar nenhum caractere.
fn system_names(item: &ItemPath) -> Option<PathBuf> {
    let names = item.names().map(|name| {
        let name = system_name(name)?;
        is_plain_name(name).then_some(name)
    });
    names.collect()
}

/// No Windows, um nome com metade de um caractere não tem texto válido. Ele é
/// recusado, porque uma troca levaria a outro arquivo.
#[cfg(windows)]
fn system_name(name: &[u8]) -> Option<&OsStr> {
    str::from_utf8(name).ok().map(OsStr::new)
}

#[cfg(unix)]
fn system_name(name: &[u8]) -> Option<&OsStr> {
    use std::os::unix::ffi::OsStrExt as _;
    Some(OsStr::from_bytes(name))
}
