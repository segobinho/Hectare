//! Segue uma pasta de verdade enquanto ela muda, e compara com uma leitura nova.

#![cfg(not(target_os = "linux"))]
#![allow(clippy::unwrap_used, reason = "são testes")]

use hectare_core::Tree;
use hectare_scan::{Changes, Control, Options, Watch, rescan, scan};
use hectare_testkit::{
    compare::{check_rules, totals},
    generator::Random,
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering::Relaxed},
    thread,
    time::{Duration, Instant},
};
use tempfile::TempDir;

fn options() -> Options {
    Options {
        updatable: true,
        ..Options::default()
    }
}

fn read(root: &Path) -> Tree {
    scan(root, &options(), &Control::new()).unwrap().tree
}

/// Muda arquivos e pastas ao acaso.
struct Mess {
    random: Random,
    dirs: Vec<PathBuf>,
    files: Vec<PathBuf>,
    /// Se um arquivo pode ganhar outro nome.
    links: bool,
}

impl Mess {
    fn new(root: &Path, seed: u64, links: bool) -> Self {
        Self {
            random: Random::new(seed),
            dirs: vec![root.into()],
            files: Vec::new(),
            links,
        }
    }

    fn any_dir(&mut self) -> PathBuf {
        self.dirs[self.random.below(self.dirs.len())].clone()
    }

    fn new_name(&mut self) -> PathBuf {
        // Poucos nomes, para que um item ocupe o lugar que foi de outro.
        let name = format!("n{}", self.random.below(60));
        self.any_dir().join(name)
    }

    /// Uma mudança. Falha quando o nome já existe, e aí nada muda.
    fn step(&mut self) -> io::Result<()> {
        let choice = self.random.below(100);
        let place = self.new_name();
        if fs::symlink_metadata(&place).is_ok() && choice < 75 {
            return self.remove_at(&place);
        }
        match choice {
            0..35 => {
                fs::write(&place, vec![1; self.random.below(20_000)])?;
                self.files.push(place);
            }
            35..50 => {
                fs::create_dir(&place)?;
                self.dirs.push(place);
            }
            50..60 if self.dirs.len() > 1 => {
                let from = 1 + self.random.below(self.dirs.len() - 1);
                let from = self.dirs[from].clone();
                fs::rename(&from, &place)?;
                self.moved(&from, &place);
            }
            60..70 if !self.files.is_empty() => {
                let from = self.random.below(self.files.len());
                fs::rename(&self.files[from], &place)?;
                self.files[from] = place;
            }
            70..75 if self.links && !self.files.is_empty() => {
                let from = self.random.below(self.files.len());
                fs::hard_link(&self.files[from], &place)?;
                self.files.push(place);
            }
            75..95 if !self.files.is_empty() => {
                let at = self.random.below(self.files.len());
                fs::write(&self.files[at], vec![2; self.random.below(60_000)])?;
            }
            _ if !self.files.is_empty() => {
                let at = self.random.below(self.files.len());
                fs::remove_file(self.files.swap_remove(at))?;
            }
            _ => {}
        }
        Ok(())
    }

    fn remove_at(&mut self, place: &Path) -> io::Result<()> {
        if fs::symlink_metadata(place)?.is_dir() {
            fs::remove_dir_all(place)?;
        } else {
            fs::remove_file(place)?;
        }
        self.dirs.retain(|dir| !dir.starts_with(place));
        self.files.retain(|file| !file.starts_with(place));
        Ok(())
    }

    fn moved(&mut self, from: &Path, to: &Path) {
        for path in self.dirs.iter_mut().chain(&mut self.files) {
            if let Ok(inside) = path.strip_prefix(from) {
                *path = if inside.as_os_str().is_empty() {
                    to.into()
                } else {
                    to.join(inside)
                };
            }
        }
    }
}

/// Atualiza a árvore até `done` valer e os avisos acabarem.
fn follow(watch: &Watch, mut tree: Tree, done: &AtomicBool) -> (Tree, u32) {
    let (mut updates, mut quiet) = (0, Instant::now());
    while !done.load(Relaxed) || quiet.elapsed() < Duration::from_millis(500) {
        let notices = watch.take();
        assert!(!notices.lost && !notices.stopped, "{notices:?}");
        if notices.changes == Changes::default() {
            thread::sleep(Duration::from_millis(2));
            continue;
        }
        quiet = Instant::now();
        if let Some(new) = rescan(&tree, &notices.changes, &options(), &Control::new()).unwrap() {
            check_rules(&new);
            assert_eq!(new.memory().empty_slots, 0);
            tree = new;
            updates += 1;
        }
    }
    (tree, updates)
}

#[test]
fn ten_thousand_random_changes_match_a_new_scan() {
    compare_after_changes(false);
}

#[test]
fn ten_thousand_changes_in_files_with_several_names_match_a_new_scan() {
    compare_after_changes(true);
}

fn compare_after_changes(links: bool) {
    let seeds = std::env::var("HECTARE_SEEDS").map_or(1, |seeds| seeds.parse().unwrap());
    let first = std::env::var("HECTARE_SEED").map_or(0, |seed| seed.parse().unwrap());
    for seed in first..first + seeds {
        let root = TempDir::new().unwrap();
        let mut mess = Mess::new(root.path(), seed, links);
        for _ in 0..500 {
            _ = mess.step();
        }
        // As mudanças feitas durante a leitura também precisam aparecer.
        let watch = Watch::new(root.path()).unwrap();
        let done = AtomicBool::new(false);
        let (followed, updates) = thread::scope(|scope| {
            scope.spawn(|| {
                let failed = (0..10_000).filter(|_| mess.step().is_err()).count();
                done.store(true, Relaxed);
                assert!(failed < 3_000, "só {} mudanças", 10_000 - failed);
            });
            follow(&watch, read(root.path()), &done)
        });
        // O NTFS só atualiza o tamanho na lista de uma pasta quando o arquivo é
        // aberto por ela, e a leitura nova usa essa lista.
        for file in &mess.files {
            drop(fs::File::open(file).unwrap());
        }
        let comparable = |tree: &Tree| {
            let mut totals = totals(tree);
            if links {
                // A data também só muda na pasta pela qual o arquivo foi aberto.
                totals.values_mut().for_each(|total| total.modified = 0);
            }
            totals
        };
        let (found, expected) = (comparable(&followed), comparable(&read(root.path())));
        assert!(updates > 10, "{updates}");
        // Dos itens mais fundos para a raiz, para mostrar onde a diferença está.
        for (path, expected) in expected.iter().rev() {
            let names = path
                .iter()
                .map(|name| String::from_utf8_lossy(name).into_owned());
            let place: PathBuf = names.collect();
            let size = fs::metadata(root.path().join(&place)).unwrap().len();
            assert_eq!(found.get(path), Some(expected), "{seed}: {place:?} {size}");
        }
        assert_eq!(found.len(), expected.len(), "{seed}");
    }
}

/// Dez mil arquivos entram e saem de uma vez, com um aviso só.
#[test]
fn a_big_folder_that_enters_and_leaves_at_once() {
    let parent = TempDir::new().unwrap();
    let (root, away) = (parent.path().join("raiz"), parent.path().join("fora"));
    fs::create_dir_all(&root).unwrap();
    for dir in 0..100 {
        let dir = away.join(format!("grande/{dir}"));
        fs::create_dir_all(&dir).unwrap();
        for file in 0..100 {
            fs::write(dir.join(file.to_string()), "x").unwrap();
        }
    }
    let watch = Watch::new(&root).unwrap();
    let mut tree = read(&root);
    let done = AtomicBool::new(true);
    for (from, to) in [(&away, &root), (&root, &away)] {
        fs::rename(from.join("grande"), to.join("grande")).unwrap();
        tree = follow(&watch, tree, &done).0;
        assert_eq!(totals(&tree), totals(&read(&root)));
    }
}
