//! Compara a varredura com a simples em pastas de verdade.

#![allow(
    clippy::unwrap_used,
    reason = "o Clippy só reconhece como teste as funções com `#[test]`"
)]

use hectare_core::{Completeness, EntryKind};
use hectare_scan::{Control, Estimates, IssueKind, Operation, Options, Scan, ScanError, scan};
use hectare_testkit::{
    compare::{check_rules, expected, totals},
    reference::Totals,
    simple_scan::simple_scan,
};
use std::{
    collections::BTreeMap,
    fs,
    num::NonZeroUsize,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering::Relaxed},
    thread,
};
use tempfile::TempDir;

fn scan_with(root: &Path, threads: usize) -> Scan {
    let options = Options {
        threads: NonZeroUsize::new(threads),
        ..Options::default()
    };
    scan(root, &options, &Control::new()).unwrap()
}

/// Confere a varredura com 1, 2, 8 e 32 threads e devolve a última.
fn check(root: &Path) -> Scan {
    let expected = comparable(expected(&simple_scan(&system(root))));
    let mut last = None;
    for threads in [1, 2, 8, 32] {
        let scan = scan_with(root, threads);
        check_rules(&scan.tree);
        let found = comparable(totals(&scan.tree));
        assert_eq!(found, expected, "{threads} threads");
        assert!(!scan.cancelled);
        last = Some(scan);
    }
    last.unwrap()
}

/// No Windows, a varredura simples só estima o espaço no disco. Os testes do
/// leitor conferem esse valor com o próprio sistema.
fn comparable(mut totals: BTreeMap<Vec<Vec<u8>>, Totals>) -> BTreeMap<Vec<Vec<u8>>, Totals> {
    if cfg!(windows) {
        for total in totals.values_mut() {
            total.disk = 0;
        }
    }
    totals
}

/// Caminho que aceita nomes longos e especiais no Windows.
fn system(path: &Path) -> PathBuf {
    if cfg!(windows) {
        fs::canonicalize(path).unwrap()
    } else {
        path.to_path_buf()
    }
}

fn kinds(scan: &Scan) -> Vec<(String, EntryKind)> {
    let mut kinds: Vec<(String, EntryKind)> = scan
        .tree
        .children(scan.tree.root().id())
        .map(|entry| (String::from_utf8_lossy(entry.name()).into(), entry.kind()))
        .collect();
    kinds.sort_by(|a, b| a.0.cmp(&b.0));
    kinds
}

#[test]
fn many_folders_match_the_simple_scan() {
    let root = TempDir::new().unwrap();
    for a in 0..12 {
        for b in 0..6 {
            let dir = root.path().join(format!("a{a}/b{b}/c"));
            fs::create_dir_all(&dir).unwrap();
            for file in 0..5 {
                fs::write(
                    dir.join(format!("{file}.txt")),
                    vec![0; a * 1000 + b * file],
                )
                .unwrap();
            }
        }
    }
    let scan = check(root.path());
    assert_eq!(scan.tree.root().file_count(), 360);
    assert_eq!(scan.tree.root().dir_count(), 12 + 72 + 72);
    assert_eq!(scan.issues.total(), 0);
}

#[test]
fn an_empty_folder_has_nothing() {
    let root = TempDir::new().unwrap();
    let scan = check(root.path());
    assert_eq!(scan.tree.root().disk().bytes(), 0);
    assert_eq!(scan.tree.root().completeness(), Completeness::Complete);
}

#[test]
fn unusual_names_are_preserved() {
    let root = TempDir::new().unwrap();
    let base = system(root.path());
    let mut names = vec!["🦀 emoji", "cafe\u{301}", "café", "a b", "-x", "#%&'"];
    if cfg!(windows) {
        names.extend(["nul", "fim.", "espaço "]);
    } else {
        names.extend(["linha\nquebrada", "aspas\"", "C:"]);
    }
    for name in &names {
        fs::create_dir(base.join(name)).unwrap();
        fs::write(base.join(name).join(name), name).unwrap();
    }
    let scan = check(root.path());
    let mut found: Vec<_> = kinds(&scan).into_iter().map(|(name, _)| name).collect();
    names.sort_unstable();
    found.sort_unstable();
    assert_eq!(found, names);
    assert_eq!(scan.tree.root().file_count() as usize, names.len());
}

#[test]
#[cfg(any(windows, target_os = "linux"))]
fn invalid_unicode_is_preserved() {
    #[cfg(windows)]
    let (name, bytes) = {
        use std::os::windows::ffi::OsStringExt;
        let wide = [u16::from(b'a'), 0xD800, u16::from(b'b')];
        // WTF-8, o mesmo formato que o leitor da MFT vai produzir.
        (std::ffi::OsString::from_wide(&wide), b"a\xED\xA0\x80b")
    };
    #[cfg(target_os = "linux")]
    let (name, bytes) = {
        use std::os::unix::ffi::OsStringExt;
        (std::ffi::OsString::from_vec(b"a\xFFb".into()), b"a\xFFb")
    };
    let root = TempDir::new().unwrap();
    fs::write(root.path().join(name), "x").unwrap();
    let scan = check(root.path());
    let entry = scan.tree.children(scan.tree.root().id()).next().unwrap();
    assert_eq!(entry.name(), bytes);
}

#[test]
fn long_paths_are_read_to_the_end() {
    let root = TempDir::new().unwrap();
    let mut deep = system(root.path());
    for _ in 0..12 {
        deep.push("d".repeat(100));
        fs::create_dir(&deep).unwrap();
    }
    fs::write(deep.join("fundo"), "12345").unwrap();
    let scan = check(root.path());
    assert_eq!(scan.tree.root().logical().bytes(), 5);
    assert_eq!(scan.tree.root().dir_count(), 12);
}

/// O Linux não abre caminhos com mais de 4.096 bytes de uma vez.
#[test]
#[cfg(target_os = "linux")]
fn paths_above_the_system_limit_are_read() {
    let root = TempDir::new().unwrap();
    let build = |start: &str| {
        let top = root.path().join(start);
        let mut deep = top.clone();
        for _ in 0..30 {
            deep.push("d".repeat(100));
        }
        fs::create_dir_all(&deep).unwrap();
        fs::write(deep.join("fundo"), "12345").unwrap();
        (top, deep)
    };
    // Cada mudança de nome aumenta a profundidade sem usar um caminho longo.
    let (top, _) = build("a");
    for start in ["b", "c", "d"] {
        let (_, deep) = build(start);
        fs::rename(&top, deep.join("mais")).unwrap();
        fs::rename(root.path().join(start), &top).unwrap();
    }
    let scan = scan_with(root.path(), 4);
    assert_eq!(scan.issues.total(), 0, "{:?}", scan.issues);
    assert_eq!(scan.tree.root().dir_count(), 4 * 31);
    assert_eq!(scan.tree.root().logical().bytes(), 4 * 5);
}

#[test]
fn a_denied_folder_is_partial_and_the_rest_is_read() {
    let root = TempDir::new().unwrap();
    let denied = root.path().join("negada");
    fs::create_dir(&denied).unwrap();
    fs::write(denied.join("dentro"), "x").unwrap();
    fs::write(root.path().join("fora"), "123").unwrap();
    let scan = {
        let _denied = Denied::new(&denied);
        assert!(
            fs::read_dir(&denied).is_err(),
            "o teste não conseguiu negar o acesso"
        );
        check(root.path())
    };
    assert_eq!(scan.tree.root().logical().bytes(), 3);
    assert_eq!(scan.tree.root().completeness(), Completeness::PartialBelow);
    let [issue] = scan.issues.details() else {
        panic!("{:?}", scan.issues);
    };
    assert_eq!(issue.path, std::path::absolute(&denied).unwrap());
    assert_eq!(
        (issue.operation, issue.kind),
        (Operation::ListDir, IssueKind::Denied)
    );
    assert!(issue.code.is_some());
}

/// Nega a leitura de uma pasta enquanto existir.
struct Denied<'a>(&'a Path);

impl<'a> Denied<'a> {
    fn new(path: &'a Path) -> Self {
        Self::set(path, true);
        Self(path)
    }

    #[cfg(unix)]
    fn set(path: &Path, denied: bool) {
        use std::os::unix::fs::PermissionsExt;
        let mode = if denied { 0o000 } else { 0o755 };
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    #[cfg(windows)]
    fn set(path: &Path, denied: bool) {
        // S-1-1-0 é o grupo "Todos" em qualquer idioma.
        let change: &[&str] = if denied {
            &["/deny", "*S-1-1-0:(RD)"]
        } else {
            &["/remove:d", "*S-1-1-0"]
        };
        run(std::process::Command::new("icacls").arg(path).args(change));
    }
}

impl Drop for Denied<'_> {
    fn drop(&mut self) {
        Self::set(self.0, false);
    }
}

#[cfg(windows)]
fn run(command: &mut std::process::Command) {
    let output = command.output().unwrap();
    assert!(output.status.success(), "{output:?}");
}

#[test]
#[cfg(windows)]
fn junctions_are_listed_and_not_followed() {
    let root = TempDir::new().unwrap();
    let target = root.path().join("alvo");
    fs::create_dir(&target).unwrap();
    fs::write(target.join("a"), "123").unwrap();
    // Uma aponta para a vizinha e a outra, para a pasta de cima, em ciclo.
    for (name, to) in [("juncao", target.as_path()), ("alvo\\ciclo", root.path())] {
        let link = root.path().join(name);
        run(std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .args([link.as_path(), to]));
    }
    let scan = check(root.path());
    assert_eq!(
        kinds(&scan),
        [
            ("alvo".into(), EntryKind::Dir),
            ("juncao".into(), EntryKind::Link)
        ]
    );
    assert_eq!(scan.tree.root().logical().bytes(), 3);
    // Quem escolhe a própria junção quer ver o destino.
    let through = scan_with(&root.path().join("juncao"), 2);
    assert_eq!(through.tree.root().logical().bytes(), 3);
}

#[test]
fn symbolic_links_are_listed_and_not_followed() {
    let root = TempDir::new().unwrap();
    let dir = root.path().join("pasta");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("a"), vec![7; 5000]).unwrap();
    let links = [
        ("arquivo", dir.join("a"), false),
        ("ciclo", root.path().to_path_buf(), true),
        ("para-pasta", dir, true),
        ("quebrado", root.path().join("nada"), false),
    ];
    for (name, target, is_dir) in &links {
        if let Err(error) = symlink(target, &root.path().join(name), *is_dir) {
            // Código 1314: a conta não tem esse direito no Windows. No GitHub
            // ele existe, e lá a falta não passa em silêncio.
            assert_eq!(error.raw_os_error(), Some(1314), "{error}");
            assert!(
                std::env::var_os("CI").is_none(),
                "links simbólicos não testados"
            );
            eprintln!("links simbólicos não testados: exigem administrador");
            return;
        }
    }
    let scan = check(root.path());
    let found = kinds(&scan);
    for (name, ..) in links {
        assert!(found.contains(&(name.into(), EntryKind::Link)), "{found:?}");
    }
    assert_eq!(scan.tree.root().dir_count(), 1);
}

#[cfg(unix)]
fn symlink(target: &Path, link: &Path, _: bool) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(windows)]
fn symlink(target: &Path, link: &Path, is_dir: bool) -> std::io::Result<()> {
    use std::os::windows::fs::{symlink_dir, symlink_file};
    if is_dir {
        symlink_dir(target, link)
    } else {
        symlink_file(target, link)
    }
}

#[test]
fn files_with_several_names_count_once() {
    let root = TempDir::new().unwrap();
    for dir in ["b", "a", "c"] {
        fs::create_dir(root.path().join(dir)).unwrap();
    }
    fs::write(root.path().join("b/x"), vec![1; 10]).unwrap();
    for name in ["a/y", "c/z"] {
        fs::hard_link(root.path().join("b/x"), root.path().join(name)).unwrap();
    }
    // No Windows, só o nome usado para gravar mostra o tamanho novo na lista.
    fs::write(root.path().join("c/z"), vec![1; 100_000]).unwrap();
    for threads in [1, 8] {
        let scan = scan_with(root.path(), threads);
        assert_eq!(scan.estimates, Estimates::default());
        let tree = &scan.tree;
        assert_eq!(tree.root().logical().bytes(), 100_000);
        assert!((100_000..200_000).contains(&tree.root().disk().bytes()));
        assert_eq!(tree.root().file_count(), 3);
        let counted = tree
            .children(tree.root().id())
            .find(|dir| dir.logical().bytes() > 0);
        assert_eq!(counted.unwrap().name(), b"a");
    }
}

#[test]
#[cfg(target_os = "linux")]
fn special_items_have_no_size() {
    let root = TempDir::new().unwrap();
    let _socket = std::os::unix::net::UnixListener::bind(root.path().join("tomada")).unwrap();
    let scan = check(root.path());
    assert_eq!(kinds(&scan), [("tomada".into(), EntryKind::Other)]);
}

/// `/proc` é outro volume em qualquer Linux.
#[test]
#[cfg(target_os = "linux")]
fn other_volumes_are_not_entered() {
    let control = Control::new();
    thread::scope(|scope| {
        let scan = scope.spawn(|| scan(Path::new("/"), &Options::default(), &control));
        // Basta a raiz, que é lida primeiro.
        while control.progress().items == 0 {
            thread::yield_now();
        }
        control.cancel();
        let scan = scan.join().unwrap().unwrap();
        assert!(kinds(&scan).contains(&("proc".into(), EntryKind::Link)));
    });
}

#[test]
#[cfg(target_os = "linux")]
fn total_matches_du() {
    use std::os::unix::fs::MetadataExt;
    let root = TempDir::new().unwrap();
    for index in 0..40_usize {
        let dir = root.path().join(format!("p{}/q{index}", index % 7));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("f"), vec![1; index * 977]).unwrap();
        fs::hard_link(dir.join("f"), dir.join("g")).unwrap();
    }
    // Um arquivo esparso: muito conteúdo e quase nenhum espaço.
    let sparse = fs::File::create(root.path().join("esparso")).unwrap();
    sparse.set_len(8 << 40).unwrap();

    let output = std::process::Command::new("du")
        .args(["-s", "-B1"])
        .arg(root.path())
        .output()
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    let du: u64 = text.split_whitespace().next().unwrap().parse().unwrap();
    // O `du` também conta o espaço das próprias pastas.
    let mut dirs = 0;
    let mut pending = vec![root.path().to_path_buf()];
    while let Some(dir) = pending.pop() {
        dirs += fs::metadata(&dir).unwrap().blocks() * 512;
        let inside = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().path());
        pending.extend(inside.filter(|path| path.is_dir()));
    }
    let scan = check(root.path());
    assert_eq!(scan.tree.root().disk().bytes(), du - dirs);
    assert!(scan.tree.root().logical().bytes() > 8 << 40);
}

#[test]
fn a_disk_in_use_never_breaks_the_scan() {
    let root = TempDir::new().unwrap();
    for index in 0..50 {
        fs::create_dir(root.path().join(format!("fixa{index}"))).unwrap();
    }
    let stop = AtomicBool::new(false);
    thread::scope(|scope| {
        for writer in 0..2 {
            let (stop, root) = (&stop, root.path());
            scope.spawn(move || {
                for round in 0.. {
                    if stop.load(Relaxed) {
                        return;
                    }
                    let dir = root.join(format!("fixa{}/w{writer}-{round}", round % 50));
                    // Apagar pode falhar enquanto a varredura lê a pasta.
                    _ = fs::create_dir(&dir);
                    _ = fs::write(dir.join("x"), vec![0; round % 9000]);
                    if round % 3 != 0 {
                        _ = fs::remove_dir_all(&dir);
                    }
                }
            });
        }
        for _ in 0..40 {
            check_rules(&scan_with(root.path(), 8).tree);
        }
        stop.store(true, Relaxed);
    });
    check(root.path());
}

#[test]
fn an_invalid_root_is_a_clear_error() {
    let root = TempDir::new().unwrap();
    let missing = root.path().join("nada");
    let file = root.path().join("arquivo");
    fs::write(&file, "x").unwrap();
    let start = |path: &Path| scan(path, &Options::default(), &Control::new()).unwrap_err();
    assert!(matches!(start(&missing), ScanError::Root { path, .. } if path == missing));
    assert!(matches!(start(&file), ScanError::NotADir(path) if path == file));
    assert!(matches!(start(Path::new("")), ScanError::Root { .. }));
}

#[test]
fn progress_reaches_the_totals_and_names_folders_for_people() {
    let root = TempDir::new().unwrap();
    fs::create_dir(root.path().join("p")).unwrap();
    fs::write(root.path().join("p/a"), "abc").unwrap();
    let control = Control::new();
    assert_eq!(control.progress().current, None);
    let scan = scan(root.path(), &Options::default(), &control).unwrap();
    let progress = control.progress();
    assert_eq!(progress.items, 2);
    assert_eq!(progress.disk, scan.tree.root().disk());
    let current = progress.current.unwrap();
    assert!(
        current.starts_with(std::path::absolute(root.path()).unwrap()),
        "{current:?}"
    );
}

#[test]
fn a_cancelled_scan_says_so() {
    let root = TempDir::new().unwrap();
    let control = Control::new();
    control.cancel();
    let scan = scan(root.path(), &Options::default(), &control).unwrap();
    assert!(scan.cancelled);
    assert_eq!(scan.tree.root().completeness(), Completeness::Partial);
}

#[test]
fn ignored_folders_appear_but_are_not_read() {
    let folder = TempDir::new().unwrap();
    let root = folder.path();
    for path in ["a/sai/fundo", "sai", "b"] {
        fs::create_dir_all(root.join(path)).unwrap();
        fs::write(root.join(path).join("arquivo"), [1; 10]).unwrap();
    }
    for threads in [1, 8] {
        let options = Options {
            threads: NonZeroUsize::new(threads),
            ignored: vec![
                root.join("a").join("sai"),
                root.join("b"),
                root.to_path_buf(),
            ],
            ..Options::default()
        };
        let scan = scan(root, &options, &Control::new()).unwrap();
        check_rules(&scan.tree);
        // Só sobra o arquivo da outra pasta chamada `sai`.
        assert_eq!(scan.tree.root().file_count(), 1);
        assert_eq!(scan.tree.root().dir_count(), 4);
        let ignored: Vec<_> = scan
            .tree
            .children(scan.tree.root().id())
            .filter(hectare_core::Entry::is_ignored)
            .map(|entry| (entry.name().to_vec(), entry.disk().bytes()))
            .collect();
        assert_eq!(ignored, [(b"b".to_vec(), 0)]);
        assert_eq!(scan.tree.root().completeness(), Completeness::Complete);
    }
}
