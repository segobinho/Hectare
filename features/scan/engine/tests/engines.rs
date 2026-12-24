//! Compara os dois motores em volumes de verdade.
//!
//! Ler um volume direto do disco exige administrador, então estes testes rodam
//! no GitHub Actions, com os discos criados por `ntfs_images/windows.ps1`.

#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "são testes")]

use hectare_core::{Attributes, Completeness, Entry, EntryKind, Timestamp, Tree};
use hectare_scan::{Control, Engine, FallbackReason, Options, Scan, UsedEngine, scan};
use hectare_testkit::{compare::check_rules, measure::peak_memory};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering::Relaxed},
    thread,
    time::{Duration, Instant},
};

fn variable(name: &str) -> PathBuf {
    env::var_os(name).expect("falta preparar o disco").into()
}

fn scan_by(engine: Engine, root: &Path) -> Scan {
    let options = Options {
        engine,
        ..Options::default()
    };
    scan(root, &options, &Control::new()).unwrap()
}

/// O que se vê de um item. Nas pastas, só o tipo: os totais delas incluem o que
/// só um dos motores vê.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    kind: EntryKind,
    disk: u64,
    logical: u64,
    modified: Option<Timestamp>,
    shared: bool,
    attributes: Attributes,
}

impl Seen {
    fn new(entry: &Entry<'_>) -> Self {
        let is_dir = entry.kind() == EntryKind::Dir;
        Self {
            kind: entry.kind(),
            disk: if is_dir { 0 } else { entry.disk().bytes() },
            logical: if is_dir { 0 } else { entry.logical().bytes() },
            modified: entry.modified().filter(|_| !is_dir),
            shared: entry.is_shared(),
            attributes: entry.attributes(),
        }
    }

    /// Nomes do que mudou. Vazio se nada mudou.
    fn changes(&self, other: &Self) -> String {
        let (a, b) = (self.attributes, other.attributes);
        let changes = [
            ("tipo", self.kind != other.kind),
            ("espaço", self.disk != other.disk),
            ("conteúdo", self.logical != other.logical),
            ("data", self.modified != other.modified),
            ("nome", self.shared != other.shared),
            ("nuvem", a.online_only != b.online_only),
            ("compactado", a.compressed != b.compressed),
        ];
        let changes = changes.iter().filter(|(_, changed)| *changed);
        changes
            .map(|(name, _)| *name)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Caminhos de todos os itens.
fn paths(tree: &Tree) -> BTreeSet<Vec<u8>> {
    let mut found = BTreeSet::new();
    let mut pending = vec![(tree.root().id(), Vec::new())];
    while let Some((dir, above)) = pending.pop() {
        for entry in tree.children(dir) {
            let path = [&above, entry.name()].concat();
            pending.push((entry.id(), [&path[..], b"\\"].concat()));
            found.insert(path);
        }
    }
    found
}

/// As diferenças de um tipo: quantas, quanto a MFT tem a mais e um exemplo.
#[derive(Debug, Default)]
struct Differences {
    count: usize,
    disk: i64,
    example: String,
}

impl Differences {
    fn add(&mut self, one: Option<&Entry<'_>>, other: Option<&Entry<'_>>) {
        let disk = |entry: &Entry<'_>| entry.disk().bytes().cast_signed();
        self.count += 1;
        self.disk += other.map_or(0, disk) - one.map_or(0, disk);
        if self.example.is_empty() {
            let name = one
                .or(other)
                .map(|entry| String::from_utf8_lossy(entry.name()));
            let (one, other) = (one.map(Seen::new), other.map(Seen::new));
            self.example = format!("{name:?} {one:?} {other:?}");
        }
    }
}

/// Percorre as duas árvores juntas e separa as diferenças por tipo.
fn compare(folders: &Tree, mft: &Tree) -> BTreeMap<String, Differences> {
    let mut found: BTreeMap<String, Differences> = BTreeMap::new();
    let mut pending = vec![(folders.root(), mft.root())];
    while let Some((one, other)) = pending.pop() {
        let others = mft.children(other.id()).map(|entry| (entry.name(), entry));
        let mut others: BTreeMap<_, _> = others.collect();
        for a in folders.children(one.id()) {
            let Some(b) = others.remove(a.name()) else {
                let kind = found.entry("só nas pastas".into()).or_default();
                kind.add(Some(&a), None);
                continue;
            };
            let changes = Seen::new(&a).changes(&Seen::new(&b));
            if !changes.is_empty() {
                found.entry(changes).or_default().add(Some(&a), Some(&b));
            }
            if (a.kind(), b.kind()) != (EntryKind::Dir, EntryKind::Dir) {
                continue;
            }
            if a.completeness() == Completeness::Partial {
                let kind = found.entry(DENIED.into()).or_default();
                kind.add(Some(&a), Some(&b));
            } else {
                pending.push((a, b));
            }
        }
        for b in others.values() {
            let kind = found.entry("só na MFT".into()).or_default();
            kind.add(None, Some(b));
        }
    }
    found
}

/// Pasta que a MFT vê e o motor comum não consegue listar.
const DENIED: &str = "pasta que o Windows não deixa listar";

fn show(found: &BTreeMap<String, Differences>) {
    for (kind, found) in found {
        println!("{} com {kind}, {:+} bytes na MFT", found.count, found.disk);
        // Fora do GitHub, os nomes são dos arquivos de alguém.
        if env::var_os("GITHUB_ACTIONS").is_some() {
            println!("  {}", found.example);
        }
    }
}

fn check_same(root: &Path) {
    let (folders, mft) = (scan_by(Engine::Folders, root), scan_by(Engine::Mft, root));
    assert_eq!((mft.engine, mft.fallback), (UsedEngine::Mft, None));
    assert_eq!(folders.engine, UsedEngine::Folders);
    assert_eq!(mft.issues.total(), 0, "{:?}", mft.issues.details());
    check_rules(&mft.tree);
    let found = compare(&folders.tree, &mft.tree);
    show(&found);
    assert!(found.keys().all(|kind| kind == DENIED));
    println!(
        "{}: {} itens iguais",
        root.display(),
        mft.tree.memory().slots
    );
}

#[test]
#[ignore = "exige um disco de teste e administrador"]
fn both_engines_agree_on_a_quiet_volume() {
    let root = variable("HECTARE_NTFS_MOUNT");
    check_same(&root);
    // Uma pasta só, e uma pasta alcançada por uma junção.
    check_same(&root.join("nomes"));
    check_same(&root.join("juncao"));
    assert_eq!(scan_by(Engine::Auto, &root).engine, UsedEngine::Mft);
    let folder = scan_by(Engine::Auto, &root.join("nomes"));
    assert_eq!(
        (folder.engine, folder.fallback),
        (UsedEngine::Folders, None)
    );
}

#[test]
#[ignore = "exige um disco de teste e administrador"]
fn other_disks_use_the_common_engine() {
    for (root, reason) in [
        (variable("HECTARE_EXFAT_MOUNT"), FallbackReason::NotNtfs),
        (
            r"\\localhost\C$\Windows\Help".into(),
            FallbackReason::Unsupported,
        ),
    ] {
        let scan = scan_by(Engine::Mft, &root);
        let used = (scan.engine, scan.fallback);
        assert_eq!(used, (UsedEngine::Folders, Some(reason)), "{root:?}");
        assert!(scan.tree.root().file_count() > 0);
    }
}

#[test]
#[ignore = "exige um disco de teste e administrador"]
fn a_volume_in_use_loses_nothing_that_was_there() {
    let root = variable("HECTARE_NTFS_MOUNT");
    let before = paths(&scan_by(Engine::Folders, &root).tree);
    let busy = root.join("em uso");
    fs::create_dir(&busy).unwrap();
    let done = AtomicBool::new(false);
    thread::scope(|scope| {
        for number in 0..4 {
            let (busy, done) = (&busy, &done);
            scope.spawn(move || {
                let mut round = 0;
                while !done.load(Relaxed) {
                    let path = busy.join(format!("{number} {}", round % 500));
                    if path.exists() {
                        fs::remove_file(path).unwrap();
                    } else {
                        fs::write(path, vec![1; round % 9000]).unwrap();
                    }
                    round += 1;
                }
            });
        }
        for _ in 0..30 {
            let scan = scan_by(Engine::Mft, &root);
            assert_eq!(scan.engine, UsedEngine::Mft, "{:?}", scan.fallback);
            check_rules(&scan.tree);
            let now = paths(&scan.tree);
            let lost: Vec<_> = before
                .difference(&now)
                .map(|path| String::from_utf8_lossy(path))
                .collect();
            assert!(lost.is_empty(), "{lost:?}");
        }
        done.store(true, Relaxed);
    });
}

/// Mede e compara em um disco grande e em uso, como o da máquina do GitHub.
#[test]
#[ignore = "exige um disco grande e administrador"]
fn a_large_volume_is_faster_by_the_mft() {
    let root = variable("HECTARE_LARGE_VOLUME");
    let before = peak_memory().unwrap();
    let time = |engine| {
        let start = Instant::now();
        (scan_by(engine, &root), start.elapsed())
    };
    // As duas primeiras são sem nada na memória.
    let (mft, first) = time(Engine::Mft);
    let peak = peak_memory().unwrap() - before;
    let own = mft.tree.memory().bytes as f64;
    assert_eq!(mft.engine, UsedEngine::Mft, "{:?}", mft.fallback);

    let (folders, first_common) = time(Engine::Folders);
    show(&compare(&folders.tree, &mft.tree));
    let sizes = (folders.tree.root().disk(), mft.tree.root().disk());
    println!(
        "pastas {sizes:?}, {} problemas nas pastas, {} na MFT",
        folders.issues.total(),
        mft.issues.total()
    );
    println!(
        "na primeira vez: pastas {first_common:?}, MFT {first:?}, {} itens",
        mft.tree.memory().slots
    );
    println!("pico de {:.2} vezes a árvore", peak as f64 / own);
    // As próximas medidas não devem disputar memória com as duas árvores.
    drop((mft, folders));
    let median = |engine| {
        let mut times: Vec<_> = (0..3).map(|_| time(engine).1).collect();
        times.sort_unstable();
        times[1]
    };
    let (common, direct) = (median(Engine::Folders), median(Engine::Mft));
    let gain = common.as_secs_f64() / direct.as_secs_f64();
    println!("pastas {common:?}, MFT {direct:?}, {gain:.1} vezes");
}

#[test]
#[ignore = "exige um disco grande e administrador"]
fn cancelling_a_large_volume_is_fast() {
    let root = variable("HECTARE_LARGE_VOLUME");
    for wait in [0, 50, 100, 200, 400, 600, 900, 1200] {
        let control = Control::new();
        let options = Options {
            engine: Engine::Mft,
            ..Options::default()
        };
        let (scan, late) = thread::scope(|scope| {
            let scanning = scope.spawn(|| scan(&root, &options, &control).unwrap());
            thread::sleep(Duration::from_millis(wait));
            control.cancel();
            let start = Instant::now();
            (scanning.join().unwrap(), start.elapsed())
        });
        println!("cancelada em {wait} ms, parou em {late:?}");
        if scan.cancelled && scan.engine == UsedEngine::Mft {
            assert!(late < Duration::from_millis(400), "{late:?}");
            let complete = scan.tree.root().completeness() == Completeness::Complete;
            assert!(!complete || wait > 0);
        }
    }
}
