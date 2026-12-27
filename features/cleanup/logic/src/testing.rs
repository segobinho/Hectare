//! Uma pasta temporária com arquivos inventados, para os testes que apagam.

#![allow(
    clippy::unwrap_used,
    reason = "o Clippy só reconhece como teste as funções com `#[test]`"
)]

use crate::{
    Guard, Method, Outcome, Plan, Progress, Target, prepare, run,
    sys::{Folder, Hold, Kind},
};
use hectare_core::{Batch, ByteSize, FileKey, Item, ItemPath, Tree, TreeBuilder};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

pub(crate) struct Ground {
    pub(crate) folder: TempDir,
}

impl Ground {
    /// Cria arquivos com o próprio nome como conteúdo. Uma barra no fim cria
    /// uma pasta vazia.
    pub(crate) fn new(files: &[&str]) -> Self {
        let ground = Self {
            folder: tempfile::tempdir().unwrap(),
        };
        for file in files {
            if file.ends_with('/') {
                fs::create_dir_all(ground.at(file)).unwrap();
            } else {
                ground.write(file, file);
            }
        }
        ground
    }

    pub(crate) fn at(&self, path: &str) -> PathBuf {
        // Sem barras misturadas no Windows.
        self.folder.path().join(path).components().collect()
    }

    pub(crate) fn write(&self, path: &str, content: &str) {
        let path = self.at(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// Todos os caminhos que existem agora, sem entrar em links.
    pub(crate) fn list(&self) -> BTreeSet<String> {
        fn walk(folder: &Path, before: &str, found: &mut BTreeSet<String>) {
            for item in fs::read_dir(folder).unwrap() {
                let item = item.unwrap();
                let name = format!("{before}{}", item.file_name().to_string_lossy());
                if item.metadata().unwrap().is_dir() {
                    walk(&item.path(), &format!("{name}/"), found);
                }
                found.insert(name);
            }
        }
        let mut found = BTreeSet::new();
        walk(self.folder.path(), "", &mut found);
        found
    }

    pub(crate) fn scan(&self) -> Tree {
        let root = fs::canonicalize(self.folder.path()).unwrap();
        let mut builder = TreeBuilder::new(b"/").unwrap();
        let ids = builder.dir_ids();
        let mut pending = vec![(builder.root_dir(), root)];
        while let Some((dir, path)) = pending.pop() {
            let folder = Folder::open(&path, Hold::Free).unwrap();
            let mut batch = Batch::new(dir);
            for child in folder.children().unwrap() {
                let child = child.unwrap();
                let (identity, names) = folder.identify(&child.name).unwrap();
                let size = ByteSize::new(child.facts.size);
                let item = match child.facts.kind {
                    Kind::Dir => {
                        let id = ids.next().unwrap();
                        pending.push((id, path.join(&child.name)));
                        Item::dir(id)
                    }
                    Kind::File => {
                        let file = Item::file(size, size).with_modified(identity.seconds);
                        if names > 1 {
                            file.with_key(FileKey(identity.index.into()))
                        } else {
                            file
                        }
                    }
                    _ => Item::link(ByteSize::ZERO, ByteSize::ZERO),
                };
                batch.push(child.name.as_encoded_bytes(), item).unwrap();
            }
            builder.add(&batch).unwrap();
        }
        builder.finish().unwrap()
    }

    /// Descreve itens pelo caminho, como a leitura de agora os vê.
    pub(crate) fn targets(&self, items: &[&str]) -> Vec<Target> {
        let tree = self.scan();
        let items: Vec<_> = items.iter().map(|item| address(item)).collect();
        let found: Vec<_> = items.iter().filter_map(|item| tree.find(item)).collect();
        assert_eq!(found.len(), items.len(), "algum item não existe");
        Target::all(&tree, self.folder.path(), &found)
    }

    pub(crate) fn plan(&self, items: &[&str]) -> Plan {
        prepare(&self.targets(items), &guard(), &Progress::default())
    }

    /// Lê, confere e exclui de vez.
    pub(crate) fn delete(&self, items: &[&str]) -> Vec<Outcome> {
        delete_now(self.plan(items))
    }
}

pub(crate) fn delete_now(plan: Plan) -> Vec<Outcome> {
    run(plan, Method::Delete, &guard(), &Progress::default())
}

pub(crate) fn address(path: &str) -> ItemPath {
    path.split('/').fold(ItemPath::root(), |folder, name| {
        folder.child(name.as_bytes())
    })
}

pub(crate) fn guard() -> Guard {
    Guard::new(&[]).unwrap()
}

/// Cria um link para uma pasta. No Windows, uma junção, que não pede permissão.
pub(crate) fn link_dir(target: &Path, link: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    {
        let mut command = std::process::Command::new("cmd");
        command.args(["/C", "mklink", "/J"]).arg(link).arg(target);
        assert!(command.output().unwrap().status.success());
    }
}
