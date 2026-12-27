//! Tudo que está dentro de uma pasta, para saber se ela mudou.

use crate::{
    Progress, Reason,
    sys::{Child, Folder, Hold, Kind, is_volume_link},
};
use std::{
    ffi::OsStr,
    hash::{BuildHasher as _, RandomState},
    path::{Path, PathBuf},
};

#[cfg(test)]
mod tests;

/// Um retrato do conteúdo de uma pasta: um número de 64 bits por item.
///
/// Cada número resume o caminho, o tipo, o tamanho e a data. A chave é
/// sorteada, então ninguém consegue preparar dois itens com o mesmo número.
#[derive(Clone, Debug, Default)]
pub(crate) struct Contents {
    key: RandomState,
    /// Em ordem.
    marks: Vec<u64>,
    pub(crate) files: u64,
    pub(crate) bytes: u64,
    pub(crate) has_cloud: bool,
    /// Outro disco está montado em algum ponto daqui.
    pub(crate) has_mount: bool,
}

impl Contents {
    /// Lê uma pasta inteira, sem seguir links.
    pub(crate) fn read(path: &Path, progress: &Progress) -> Result<Self, Reason> {
        let mut contents = Self::default();
        let key = contents.key.clone();
        visit(path, |inside, child| {
            if progress.is_stopped() {
                return Err(Reason::Stopped);
            }
            contents.marks.push(mark(&key, inside, child));
            contents.has_cloud |= child.facts.is_cloud;
            contents.has_mount |= match child.facts.kind {
                Kind::Mount => true,
                Kind::DirLink => is_volume_link(&path.join(inside).join(&child.name)),
                _ => false,
            };
            if child.facts.kind != Kind::Dir {
                contents.files += 1;
                contents.bytes += child.facts.size;
                progress.add(1, child.facts.size);
            }
            Ok(())
        })?;
        contents.marks.sort_unstable();
        Ok(contents)
    }

    /// Indica se este item estava na pasta, igual, quando ela foi lida.
    pub(crate) fn has(&self, inside: &Path, child: &Child) -> bool {
        let mark = mark(&self.key, inside, child);
        self.marks.binary_search(&mark).is_ok()
    }

    /// Indica se nada entrou nem mudou desde a leitura. O que saiu não conta.
    pub(crate) fn covers(&self, path: &Path, progress: &Progress) -> Result<bool, Reason> {
        let result = visit(path, |inside, child| {
            if progress.is_stopped() {
                Err(Reason::Stopped)
            } else if self.has(inside, child) {
                Ok(())
            } else {
                Err(Reason::Changed)
            }
        });
        match result {
            Ok(()) => Ok(true),
            Err(Reason::Changed) => Ok(false),
            Err(reason) => Err(reason),
        }
    }
}

fn mark(key: &RandomState, inside: &Path, child: &Child) -> u64 {
    let facts = &child.facts;
    // A data de uma pasta muda quando algo sai dela. O conteúdo já é
    // conferido item por item.
    let about = (facts.kind != Kind::Dir).then_some((facts.size, facts.modified));
    let folder = inside.as_os_str();
    let name: &OsStr = &child.name;
    key.hash_one((folder, name, facts.kind, about))
}

/// Chama `see` para cada item, com a pasta em que ele está, a partir de `path`.
fn visit(
    path: &Path,
    mut see: impl FnMut(&Path, &Child) -> Result<(), Reason>,
) -> Result<(), Reason> {
    // Sem recursão, uma pasta muito funda não esgota a pilha.
    let mut pending = vec![PathBuf::new()];
    while let Some(inside) = pending.pop() {
        // `join` com um caminho vazio poria uma barra no fim.
        let folder = if inside.as_os_str().is_empty() {
            Folder::open(path, Hold::Free)?
        } else {
            Folder::open(&path.join(&inside), Hold::Free)?
        };
        for child in folder.children()? {
            let child = child?;
            see(&inside, &child)?;
            if child.facts.kind == Kind::Dir {
                pending.push(inside.join(&child.name));
            }
        }
    }
    Ok(())
}
