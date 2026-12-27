//! Exclusão de vez. Não tem volta.

use crate::{
    Guard, Outcome, Progress, Reason,
    contents::Contents,
    plan::Planned,
    sys::{Child, Children, Folder, Hold, Kind},
};
use hectare_core::ItemPath;
use std::{ffi::OsString, io, path::PathBuf};

#[cfg(test)]
mod tests;

/// Exclui um item já conferido.
pub(crate) fn delete(planned: &Planned, guard: &Guard, progress: &Progress) -> Outcome {
    let folder = match planned.hold(guard) {
        Ok(folder) => folder,
        Err(reason) => return Outcome::left(planned.item.clone(), reason),
    };
    if let Some(contents) = &planned.contents {
        return Emptying {
            contents,
            progress,
            reason: None,
            kept: 0,
        }
        .run(planned, &folder);
    }
    let facts = &planned.identity.facts;
    match folder.remove(&planned.name, facts.kind) {
        Ok(()) => {
            progress.add(1, facts.size);
            Outcome::gone(planned.item.clone())
        }
        Err(error) => Outcome::left(planned.item.clone(), error.into()),
    }
}

/// Uma pasta sendo esvaziada.
struct Level {
    name: OsString,
    item: ItemPath,
    /// Caminho a partir do item que a pessoa escolheu.
    inside: PathBuf,
    children: Children,
    /// O que já saiu, sem repetir o que está dentro de uma pasta que saiu.
    gone: Vec<ItemPath>,
    is_empty: bool,
    /// Trava a pasta até ela ficar vazia.
    folder: Folder,
}

impl Level {
    fn open(folder: Folder, name: OsString, item: ItemPath, inside: PathBuf) -> io::Result<Self> {
        Ok(Self {
            children: folder.children()?,
            folder,
            name,
            item,
            inside,
            gone: Vec::new(),
            is_empty: true,
        })
    }
}

/// Esvazia uma pasta de baixo para cima, sem recursão.
///
/// Só sai o que estava na conferência, igual. O resto fica, e também as pastas
/// que o contêm.
struct Emptying<'a> {
    contents: &'a Contents,
    progress: &'a Progress,
    /// Motivo do primeiro item que ficou.
    reason: Option<Reason>,
    kept: u64,
}

impl Emptying<'_> {
    fn run(mut self, planned: &Planned, parent: &Folder) -> Outcome {
        let item = &planned.item;
        let first = parent.open_child(&planned.name, Hold::Whole);
        let first = first.and_then(|folder| {
            Level::open(folder, planned.name.clone(), item.clone(), PathBuf::new())
        });
        let mut levels = match first {
            Ok(level) => vec![level],
            Err(error) => return Outcome::left(item.clone(), error.into()),
        };
        loop {
            // O laço sai antes de a lista ficar vazia.
            let Some(level) = levels.last_mut() else {
                return Outcome::left(item.clone(), Reason::Stopped);
            };
            if self.progress.is_stopped() {
                self.reason = Some(Reason::Stopped);
            }
            let next = if self.reason == Some(Reason::Stopped) {
                level.is_empty = false;
                None
            } else {
                level.children.next()
            };
            match next {
                Some(Ok(child)) => {
                    if let Some(deeper) = self.take(level, child) {
                        levels.push(deeper);
                    }
                }
                Some(Err(error)) => self.keep(level, error.into()),
                None => {
                    let Some(done) = levels.pop() else { continue };
                    let above = levels.last_mut();
                    let folder = above.as_ref().map_or(parent, |level| &level.folder);
                    let (gone, is_whole) = self.close(done, folder);
                    let Some(above) = above else {
                        return Outcome {
                            item: item.clone(),
                            gone,
                            reason: self.reason,
                            kept: self.kept,
                        };
                    };
                    above.is_empty &= is_whole;
                    above.gone.extend(gone);
                }
            }
        }
    }

    /// Apaga um item. Se for uma pasta, devolve-a para ser esvaziada antes.
    fn take(&mut self, level: &mut Level, child: Child) -> Option<Level> {
        let kind = child.facts.kind;
        if !self.contents.has(&level.inside, &child) {
            self.keep(level, Reason::Changed);
            return None;
        }
        let item = level.item.child(child.name.as_encoded_bytes());
        if kind == Kind::Dir {
            let inside = level.inside.join(&child.name);
            let deeper = level.folder.open_child(&child.name, Hold::Whole);
            match deeper.and_then(|folder| Level::open(folder, child.name, item, inside)) {
                Ok(deeper) => return Some(deeper),
                Err(error) => self.keep(level, error.into()),
            }
            return None;
        }
        match level.folder.remove(&child.name, kind) {
            Ok(()) => {
                self.progress.add(1, child.facts.size);
                level.gone.push(item);
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => level.gone.push(item),
            Err(error) => self.keep(level, error.into()),
        }
        None
    }

    fn keep(&mut self, level: &mut Level, reason: Reason) {
        level.is_empty = false;
        self.kept += 1;
        self.reason.get_or_insert(reason);
    }

    /// Solta a pasta e a apaga, se ficou vazia. Devolve o que saiu e se foi a
    /// pasta inteira.
    fn close(&mut self, level: Level, above: &Folder) -> (Vec<ItemPath>, bool) {
        let Level {
            name,
            item,
            children,
            gone,
            is_empty,
            folder,
            ..
        } = level;
        drop((children, folder));
        if !is_empty {
            return (gone, false);
        }
        match above.remove(&name, Kind::Dir) {
            Ok(()) => (vec![item], true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => (vec![item], true),
            Err(error) => {
                self.kept += 1;
                self.reason.get_or_insert(error.into());
                (gone, false)
            }
        }
    }
}
