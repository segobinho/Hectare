//! O que será apagado, já conferido no disco.

use crate::{
    Guard, Progress, Reason, Target,
    contents::Contents,
    sys::{Folder, Hold, Identity, Kind},
};
use hectare_core::{EntryKind, ItemPath};
use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
};

#[cfg(test)]
mod tests;

/// Um item conferido, pronto para sair.
#[derive(Debug)]
pub struct Planned {
    pub(crate) item: ItemPath,
    /// Pasta em que ele está, como o disco a conhece.
    pub(crate) folder: PathBuf,
    pub(crate) name: OsString,
    pub(crate) identity: Identity,
    /// O que há dentro, se for uma pasta.
    pub(crate) contents: Option<Contents>,
    seen: u64,
    is_cloud: bool,
    has_other_names: bool,
}

impl Planned {
    /// Endereço na árvore.
    #[must_use]
    pub const fn item(&self) -> &ItemPath {
        &self.item
    }

    /// Quantos arquivos saem.
    #[must_use]
    pub fn files(&self) -> u64 {
        self.contents.as_ref().map_or(1, |contents| contents.files)
    }

    /// Tamanho do conteúdo que sai, em bytes.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        let contents = self.contents.as_ref();
        contents.map_or(self.identity.facts.size, |contents| contents.bytes)
    }

    /// Quantos arquivos a pasta tinha na leitura, se a quantidade mudou.
    #[must_use]
    pub fn files_before(&self) -> Option<u64> {
        (self.contents.is_some() && self.files() != self.seen).then_some(self.seen)
    }

    /// Um serviço de nuvem cuida do item. Apagar aqui apaga lá também.
    #[must_use]
    pub const fn is_cloud(&self) -> bool {
        self.is_cloud
    }

    /// O arquivo tem outro nome que a leitura não viu, então apagar este não
    /// libera espaço.
    #[must_use]
    pub const fn has_other_names(&self) -> bool {
        self.has_other_names
    }
}

/// O que será apagado e o que já se sabe que fica.
///
/// Só [`prepare`] cria um. Por isso, um item que não foi conferido nunca chega
/// a [`run`](crate::run).
#[derive(Debug, Default)]
pub struct Plan {
    pub(crate) items: Vec<Planned>,
    pub(crate) refused: Vec<(ItemPath, Reason)>,
}

impl Plan {
    /// Itens que saem, na ordem pedida.
    #[must_use]
    pub fn items(&self) -> &[Planned] {
        &self.items
    }

    /// Itens que ficam, e por quê.
    #[must_use]
    pub fn refused(&self) -> &[(ItemPath, Reason)] {
        &self.refused
    }

    /// Total de arquivos que saem.
    #[must_use]
    pub fn files(&self) -> u64 {
        self.items.iter().map(Planned::files).sum()
    }
}

/// Confere no disco cada item pedido. Nada é apagado.
#[must_use]
pub fn prepare(targets: &[Target], guard: &Guard, progress: &Progress) -> Plan {
    let mut plan = Plan::default();
    for target in targets {
        match check(target, guard, progress) {
            Ok(planned) => plan.items.push(planned),
            Err(reason) => plan.refused.push((target.item.clone(), reason)),
        }
    }
    plan
}

fn check(target: &Target, guard: &Guard, progress: &Progress) -> Result<Planned, Reason> {
    if progress.is_stopped() {
        return Err(Reason::Stopped);
    }
    let inside = target.inside.as_ref().ok_or(Reason::Failed(0))?;
    let Some(name) = inside.file_name().map(ToOwned::to_owned) else {
        // A própria raiz da leitura.
        return Err(Reason::Protected);
    };
    // A forma que o disco devolve não é reinterpretada pelo Windows, que em
    // outras tira o ponto do fim de um nome e abre outro arquivo.
    let path = fs::canonicalize(&target.root)?.join(inside);
    let folder = path.parent().ok_or(Reason::Protected)?.to_owned();
    let (_, identity, names) = locate(&folder, &name, Hold::Free)?;
    if guard.protects(&path, &identity.facts) {
        return Err(Reason::Protected);
    }
    if !is_same(target, &identity) {
        return Err(Reason::Changed);
    }
    let is_dir = identity.facts.kind == Kind::Dir;
    let contents = is_dir
        .then(|| Contents::read(&path, progress))
        .transpose()?;
    let has_cloud = contents.as_ref().is_some_and(|contents| contents.has_cloud);
    Ok(Planned {
        item: target.item.clone(),
        seen: target.files,
        is_cloud: identity.facts.is_cloud || has_cloud || guard.is_cloud(&path),
        has_other_names: !is_dir && names > target.names,
        folder,
        name,
        identity,
        contents,
    })
}

/// Identifica um item e confirma que o caminho leva mesmo a ele, sem passar por
/// um link. Devolve também a pasta aberta, para que tudo se refira à mesma.
fn locate(
    folder: &Path,
    name: &std::ffi::OsStr,
    hold: Hold,
) -> Result<(Folder, Identity, u64), Reason> {
    if fs::canonicalize(folder)? != folder {
        return Err(Reason::Changed);
    }
    let open = Folder::open(folder, hold)?;
    let (identity, names) = open.identify(name)?;
    if !identity.facts.kind.is_link() && fs::canonicalize(folder.join(name))? != folder.join(name) {
        return Err(Reason::Changed);
    }
    Ok((open, identity, names))
}

/// Compara o item do disco com o que a leitura viu.
fn is_same(target: &Target, now: &Identity) -> bool {
    let facts = &now.facts;
    let is_kind = match target.kind {
        EntryKind::File | EntryKind::Other => facts.kind == Kind::File,
        EntryKind::Dir => facts.kind == Kind::Dir,
        EntryKind::Link => facts.kind.is_link() || facts.kind == Kind::Mount,
    };
    // A data de uma pasta, na árvore, é a do conteúdo.
    let is_file = target.kind == EntryKind::File;
    let size = target.size.filter(|_| is_file);
    let modified = target.modified.filter(|_| is_file);
    is_kind
        && size.is_none_or(|size| size.bytes() == facts.size)
        && modified.is_none_or(|modified| now.seconds == Some(modified))
}

impl Planned {
    /// Abre a pasta em que o item está e confirma que ele ainda é o mesmo que a
    /// pessoa confirmou. Enquanto ela está aberta, ninguém troca o caminho.
    pub(crate) fn hold(&self, guard: &Guard) -> Result<Folder, Reason> {
        let (folder, now, _) = locate(&self.folder, &self.name, Hold::Still)?;
        let was = &self.identity;
        let is_same = if was.facts.kind == Kind::Dir {
            // A data muda quando algo entra ou sai, e isso é conferido à parte.
            (was.volume, was.index, was.facts.kind) == (now.volume, now.index, now.facts.kind)
        } else {
            *was == now
        };
        if !is_same {
            return Err(Reason::Changed);
        }
        if guard.protects(&self.path(), &now.facts) {
            return Err(Reason::Protected);
        }
        Ok(folder)
    }

    pub(crate) fn path(&self) -> PathBuf {
        self.folder.join(&self.name)
    }
}

/// Indica se o item não está mais na pasta.
pub(crate) fn is_gone(folder: &Folder, name: &std::ffi::OsStr) -> bool {
    let error = folder.identify(name).err();
    error.is_some_and(|error| error.kind() == io::ErrorKind::NotFound)
}
