//! Varreduras com um disco simulado.

use super::walk;
use crate::{
    Control, Issues, ScanError,
    sys::{DirReader, Found, LeafKind, Visit},
    worker::{Message, PART_BYTES, Shared, run},
};
use hectare_core::{ByteSize, Completeness, DirId, Tree, TreeBuilder};
use std::{
    ffi::OsStr,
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

impl<F: Fn(usize, &mut Visit<'_>) -> io::Result<()> + Sync> DirReader for Fake<F> {
    fn read(&self, dir: &Path, visit: &mut Visit<'_>) -> io::Result<()> {
        self.0(dir.components().count() - 1, visit)
    }
}

fn file(name: &OsStr) -> Found<'_> {
    Found::Leaf {
        name,
        kind: LeafKind::File,
        disk: 2,
        logical: 1,
        modified: None,
        key: None,
    }
}

/// Coloca `dirs` pastas e `files` arquivos.
fn fill(dirs: usize, files: usize, visit: &mut Visit<'_>) {
    for index in 0..dirs + files {
        let name = format!("{index:07}");
        let name = OsStr::new(&name);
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
    walk(reader, Path::new("/"), Path::new("/"), threads, control)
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
        &control,
        TreeBuilder::new(b"/").unwrap().dir_ids(),
        root,
        TreeBuilder::new(b"/").unwrap().root_dir(),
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
    for wait in [0, 1, 20, 60] {
        let control = Control::new();
        thread::scope(|scope| {
            let scan = scope.spawn(|| start(&reader, 8, &control));
            thread::sleep(Duration::from_millis(wait));
            let asked = Instant::now();
            control.cancel();
            let (tree, _) = scan.join().unwrap().unwrap();
            let elapsed = asked.elapsed();
            assert!(elapsed < Duration::from_millis(200), "{elapsed:?}");
            assert_ne!(tree.root().completeness(), Completeness::Complete);
        });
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
            if visit(file(OsStr::new("a"))) == ControlFlow::Break(()) {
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
            (Some(OsStr::new("ruim")), io::ErrorKind::TimedOut),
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
            _ = visit(Found::Leaf {
                name: OsStr::new(name),
                kind: LeafKind::File,
                disk: u64::MAX,
                logical: 0,
                modified: None,
                key: None,
            });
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
    let (shared, queues) = Shared::new(&control, builder.dir_ids(), Path::new("/"), root, 1);
    let (sender, receiver) = mpsc::sync_channel(1);
    drop(receiver);
    shared.abort();
    run(&reader, &shared, &queues[0], &sender);
    assert_eq!(control.progress().items, 0);
}
