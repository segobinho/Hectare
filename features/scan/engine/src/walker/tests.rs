//! Varreduras com um disco simulado.

use super::walk;
use crate::{
    Control, Estimates, Issues, ScanError,
    follow::Target,
    sys::{DirReader, Found, Leaf, LeafKind, Links, Size, Visit},
    worker::{Depth, Job, Message, PART_BYTES, Shared, run},
};
use hectare_core::{
    Attributes, ByteSize, Completeness, DirId, FileKey, ItemPath, Tree, TreeBuilder,
};
use std::{
    io,
    ops::ControlFlow,
    path::Path,
    sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

/// Disco simulado por uma função que recebe a profundidade da pasta.
struct Fake<F>(F);

impl<F> DirReader for Fake<F>
where
    F: Fn(usize, &mut Visit<'_>) -> io::Result<()> + Sync,
{
    type Buffer = ();

    fn read(&self, dir: &Path, _: &mut (), visit: &mut Visit<'_>) -> io::Result<()> {
        self.0(dir.components().count() - 1, visit)
    }

    const LISTS_EXACT_SIZES: bool = true;

    fn exact_size(&self, _: &Path) -> io::Result<Size> {
        unreachable!("a lista já é exata")
    }

    fn estimates(&self) -> Estimates {
        Estimates::default()
    }
}

fn file(name: &[u8]) -> Found<'_> {
    sized(name, 2, 1)
}

fn sized(name: &[u8], disk: u64, logical: u64) -> Found<'_> {
    let leaf = Leaf {
        kind: LeafKind::File,
        size: Size { disk, logical },
        modified: None,
        links: Links::Unknown,
        attributes: Attributes::default(),
    };
    Found::Leaf { name, leaf }
}

/// Coloca `dirs` pastas e `files` arquivos.
fn fill(dirs: usize, files: usize, visit: &mut Visit<'_>) {
    for index in 0..dirs + files {
        let name = format!("{index:07}");
        let name = name.as_bytes();
        let found = if index < dirs {
            Found::Dir { name }
        } else {
            file(name)
        };
        if visit(found).is_break() {
            return;
        }
    }
}

fn start(
    reader: &impl DirReader,
    threads: usize,
    control: &Control,
) -> Result<(Tree, Issues), ScanError> {
    walk(
        reader,
        Target::plain(Path::new("/"), control),
        Path::new("/"),
        threads,
    )
}

#[test]
fn one_million_files_arrive_in_small_parts() {
    const FILES: usize = 1_000_000;
    let reader = Fake(|_, visit: &mut Visit<'_>| {
        fill(0, FILES, visit);
        Ok(())
    });
    let control = Control::new();
    let root = Path::new("/");
    let (shared, queues) = Shared::new(
        Target::plain(root, &control),
        TreeBuilder::new(b"/").unwrap().dir_ids(),
        None,
        vec![Job::start(
            root,
            TreeBuilder::new(b"/").unwrap().root_dir(),
            None,
            Depth::All,
        )],
        1,
    );
    let (sender, receiver) = mpsc::sync_channel(1);
    thread::scope(|scope| {
        let (reader, shared) = (&reader, &shared);
        for queue in queues {
            let sender = sender.clone();
            scope.spawn(move || run(reader, shared, &queue, &sender));
        }
        drop(sender);
        let Ok(Message::Parts(parts)) = receiver.recv() else {
            panic!("a pasta deveria vir em partes");
        };
        let sizes: Vec<_> = parts.iter().map(|part| part.bytes()).collect();
        assert!(sizes.len() > 100);
        assert!(sizes.iter().all(|&bytes| bytes < PART_BYTES + 1024));
        assert!(receiver.recv().is_err());
    });
    assert_eq!(control.progress().items, FILES as u64);
}

#[test]
fn huge_folders_keep_the_exact_total() {
    // Várias threads encontram pastas enormes ao mesmo tempo.
    let reader = Fake(|depth, visit: &mut Visit<'_>| {
        fill(if depth < 2 { 6 } else { 0 }, 20_000, visit);
        Ok(())
    });
    for threads in [1, 8] {
        let control = Control::new();
        let (tree, issues) = start(&reader, threads, &control).unwrap();
        let root = tree.root();
        let progress = control.progress();
        assert_eq!(
            (progress.items, progress.disk),
            (42 + 43 * 20_000, root.disk())
        );
        assert_eq!((root.dir_count(), root.file_count()), (42, 43 * 20_000));
        assert_eq!(root.disk(), ByteSize::new(2 * 43 * 20_000));
        assert_eq!(root.completeness(), Completeness::Complete);
        assert_eq!(issues.total(), 0);
    }
}

#[test]
fn cancelling_an_endless_disk_is_quick() {
    // Sempre há mais pastas, então só o cancelamento termina.
    let reader = Fake(|_, visit: &mut Visit<'_>| {
        fill(3, 200, visit);
        Ok(())
    });
    let cancel_after = |wait| {
        let control = Control::new();
        thread::scope(|scope| {
            let scan = scope.spawn(|| start(&reader, 8, &control));
            thread::sleep(Duration::from_millis(wait));
            let asked = Instant::now();
            control.cancel();
            let (tree, _) = scan.join().unwrap().unwrap();
            let elapsed = asked.elapsed();
            assert_ne!(tree.root().completeness(), Completeness::Complete);
            elapsed
        })
    };
    for wait in [0, 1, 20, 60] {
        // Uma máquina ocupada só soma tempo. A vez mais rápida é a que mede o
        // cancelamento.
        let fastest = (0..5).map(|_| cancel_after(wait)).min().unwrap();
        assert!(fastest < Duration::from_millis(200), "{fastest:?}");
    }
}

#[test]
fn cancelling_stops_inside_a_folder() {
    let seen = AtomicUsize::new(0);
    let control = Control::new();
    let reader = Fake(|_, visit: &mut Visit<'_>| {
        loop {
            if seen.fetch_add(1, Relaxed) == 50_000 {
                control.cancel();
            }
            if visit(file(b"a")) == ControlFlow::Break(()) {
                return Ok(());
            }
        }
    });
    let (tree, _) = start(&reader, 1, &control).unwrap();
    assert_eq!(seen.load(Relaxed), 50_001);
    assert_eq!(tree.root().file_count(), 50_000);
    assert_eq!(tree.root().completeness(), Completeness::Partial);
}

#[test]
fn failures_do_not_stop_the_scan() {
    let reader = Fake(|depth, visit: &mut Visit<'_>| {
        if depth == 1 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        fill(2, 3, visit);
        for (name, kind) in [
            (Some(&b"ruim"[..]), io::ErrorKind::TimedOut),
            (None, io::ErrorKind::NotFound),
        ] {
            let error = kind.into();
            _ = visit(Found::Problem { name, error });
        }
        Ok(())
    });
    let control = Control::new();
    let (tree, issues) = start(&reader, 4, &control).unwrap();
    assert_eq!(tree.root().file_count(), 3);
    assert_eq!(tree.root().completeness(), Completeness::Partial);
    assert_eq!(
        (issues.denied(), issues.failed(), issues.vanished()),
        (2, 1, 1)
    );
    assert_eq!(control.progress().issues, 3);
    let paths: Vec<_> = issues.details().iter().map(|issue| &issue.path).collect();
    assert!(paths.iter().any(|path| path.ends_with("ruim")));
    assert!(paths.iter().any(|path| path.ends_with("0000001")));
}

#[test]
fn a_folder_that_vanished_is_not_a_problem() {
    let reader = Fake(|depth, visit: &mut Visit<'_>| {
        if depth == 1 {
            return Err(io::ErrorKind::NotFound.into());
        }
        fill(1, 0, visit);
        Ok(())
    });
    let (tree, issues) = start(&reader, 2, &Control::new()).unwrap();
    assert_eq!((issues.total(), issues.vanished()), (0, 1));
    assert_eq!(tree.root().completeness(), Completeness::Complete);
}

#[test]
fn an_error_in_the_tree_ends_every_thread() {
    // A soma passa de 64 bits, e só a dona da árvore percebe.
    let reader = Fake(|_, visit: &mut Visit<'_>| {
        for name in ["a", "b"] {
            _ = visit(sized(name.as_bytes(), u64::MAX, 0));
        }
        Ok(())
    });
    let error = start(&reader, 4, &Control::new()).unwrap_err();
    assert!(matches!(error, ScanError::Tree(_)), "{error}");
}

#[test]
fn a_closed_channel_ends_the_thread() {
    let reader = Fake(|_, visit: &mut Visit<'_>| {
        fill(5, 5_000, visit);
        Ok(())
    });
    let control = Control::new();
    let builder = TreeBuilder::new(b"/").unwrap();
    let root: DirId = builder.root_dir();
    let (shared, queues) = Shared::new(
        Target::plain(Path::new("/"), &control),
        builder.dir_ids(),
        None,
        vec![Job::start(Path::new("/"), root, None, Depth::All)],
        1,
    );
    let (sender, receiver) = mpsc::sync_channel(1);
    drop(receiver);
    shared.abort();
    run(&reader, &shared, &queues[0], &sender);
    assert_eq!(control.progress().items, 0);
}

#[test]
fn attributes_reach_the_tree() {
    let reader = Fake(|_, visit: &mut Visit<'_>| {
        for (name, online_only) in [("a", true), ("b", false)] {
            let mut found = file(name.as_bytes());
            if let Found::Leaf { leaf, .. } = &mut found {
                leaf.attributes = Attributes {
                    online_only,
                    compressed: !online_only,
                };
            }
            _ = visit(found);
        }
        Ok(())
    });
    let (tree, _) = start(&reader, 1, &Control::new()).unwrap();
    for entry in tree.children(tree.root().id()) {
        let attributes = entry.attributes();
        let expected = (entry.name() == b"a", entry.name() == b"b");
        assert_eq!((attributes.online_only, attributes.compressed), expected);
    }
}

/// Tamanho que um arquivo com vários nomes tem de verdade no disco simulado.
const EXACT: Size = Size {
    disk: 4096,
    logical: 4000,
};

/// Disco em que a lista mostra um tamanho antigo para arquivos com vários
/// nomes, como acontece no Windows.
struct Stale<'a> {
    opened: AtomicUsize,
    /// Cancela depois desta quantidade de arquivos abertos.
    cancel: Option<(usize, &'a Control)>,
    fails: bool,
}

impl DirReader for Stale<'_> {
    type Buffer = ();

    /// Cem pastas, cada uma com um nome dos mesmos cinquenta arquivos.
    fn read(&self, dir: &Path, _: &mut (), visit: &mut Visit<'_>) -> io::Result<()> {
        if dir.components().count() == 1 {
            fill(100, 0, visit);
            return Ok(());
        }
        for id in 1..=50 {
            let name = format!("arquivo {id}");
            let mut found = file(name.as_bytes());
            if let Found::Leaf { leaf, .. } = &mut found {
                leaf.links = Links::Unsure(FileKey(id));
            }
            _ = visit(found);
        }
        fill(0, 10, visit);
        Ok(())
    }

    const LISTS_EXACT_SIZES: bool = false;

    fn exact_size(&self, path: &Path) -> io::Result<Size> {
        assert!(path.to_string_lossy().contains("arquivo"), "{path:?}");
        let opened = self.opened.fetch_add(1, Relaxed) + 1;
        if let Some((limit, control)) = self.cancel
            && opened == limit
        {
            control.cancel();
        }
        if self.fails {
            Err(io::ErrorKind::PermissionDenied.into())
        } else {
            Ok(EXACT)
        }
    }

    fn estimates(&self) -> Estimates {
        Estimates::default()
    }
}

#[test]
fn files_with_several_names_get_the_exact_size() {
    // Os outros mil arquivos ocupam 2 bytes cada um.
    for (fails, expected) in [(false, 2000 + 50 * 4096), (true, 2000 + 50 * 2)] {
        for threads in [1, 8] {
            let reader = Stale {
                opened: AtomicUsize::new(0),
                cancel: None,
                fails,
            };
            let (tree, _) = start(&reader, threads, &Control::new()).unwrap();
            assert_eq!(tree.root().disk().bytes(), expected);
            assert_eq!(reader.opened.load(Relaxed), 50);
        }
    }
}

#[test]
fn cancelling_stops_the_correction() {
    let control = Control::new();
    let reader = Stale {
        opened: AtomicUsize::new(0),
        cancel: Some((10, &control)),
        fails: false,
    };
    let (tree, _) = start(&reader, 1, &control).unwrap();
    assert_eq!(reader.opened.load(Relaxed), 10);
    assert_eq!(tree.root().disk().bytes(), 2000 + 10 * 4096 + 40 * 2);
}

/// Um disco com `dirs` pastas de cem arquivos, em dois níveis.
fn scan_large(dirs: usize) -> (Tree, Duration) {
    let reader = Fake(|depth, visit: &mut Visit<'_>| {
        match depth {
            0 => fill(dirs / 100, 0, visit),
            1 => fill(99, 100, visit),
            _ => fill(0, 100, visit),
        }
        Ok(())
    });
    let start_time = Instant::now();
    let (tree, issues) = start(&reader, 8, &Control::new()).unwrap();
    let elapsed = start_time.elapsed();
    assert_eq!(issues.total(), 0);
    assert_eq!(tree.root().file_count(), dirs as u32 * 100);
    (tree, elapsed)
}

/// Rode sozinho e com otimização. O pico inclui tudo que o processo já usou.
#[test]
#[ignore = "usa perto de 700 MB de memória"]
fn ten_million_items_stay_within_the_memory_limit() {
    let (small, small_time) = scan_large(10_000);
    drop(small);
    let (tree, time) = scan_large(100_000);
    let used = tree.memory().bytes as u64;
    let peak = hectare_testkit::measure::peak_memory().unwrap();
    println!("árvore: {used} bytes, pico: {peak}, tempos: {small_time:?} e {time:?}");
    assert!(peak <= used * 13 / 10 + (32 << 20), "{peak} de {used}");
    assert!(time <= small_time * 12, "{small_time:?} {time:?}");
}

#[test]
fn a_slow_folder_does_not_hold_the_previews() {
    // A pasta mais funda só responde depois que alguém viu o resto.
    let control = Control::new();
    control.follow(vec![ItemPath::root(), ItemPath::root().child(b"0000000")]);
    let seen = AtomicUsize::new(0);
    let reader = Fake(|depth, visit: &mut Visit<'_>| {
        if depth < 2 {
            fill(1, 3, visit);
            return Ok(());
        }
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            let preview = control.preview();
            if let Some(preview) = preview
                && preview.folders.len() == 2
                && preview.folders[1].items.len() == 4
            {
                assert_eq!(preview.folders[0].disk, ByteSize::new(12));
                assert_eq!(preview.folders[1].disk, ByteSize::new(6));
                seen.store(1, Relaxed);
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    });
    start(&reader, 2, &control).unwrap();
    assert_eq!(seen.load(Relaxed), 1);
}
