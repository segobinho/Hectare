use super::{Notices, Receiver, Waiting, Watch, WatchError, lock};
use crate::Changes;
use hectare_core::ItemPath;
use notify::{
    Event, EventHandler, EventKind,
    event::{CreateKind, Flag, ModifyKind, RemoveKind, RenameMode},
};
use std::{
    fs,
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tempfile::TempDir;

fn at(path: &str) -> ItemPath {
    let names = path.split('/').filter(|name| !name.is_empty());
    names.map(str::as_bytes).collect()
}

fn changes(listings: &[&str], folders: &[&str]) -> Changes {
    Changes {
        listings: listings.iter().map(|path| at(path)).collect(),
        folders: folders.iter().map(|path| at(path)).collect(),
    }
}

/// O que fica à espera depois destes avisos.
fn after(root: &Path, events: &[(EventKind, &str)]) -> Notices {
    let mut waiting = Waiting::new(root.into());
    for (kind, path) in events {
        waiting.receive(&Event::new(*kind).add_path(root.join(path)));
    }
    waiting.notices
}

const FILE: EventKind = EventKind::Create(CreateKind::File);
const FOLDER: EventKind = EventKind::Create(CreateKind::Folder);
const REMOVED: EventKind = EventKind::Remove(RemoveKind::Any);
const CHANGED: EventKind = EventKind::Modify(ModifyKind::Any);
const TO: EventKind = EventKind::Modify(ModifyKind::Name(RenameMode::To));
const FROM: EventKind = EventKind::Modify(ModifyKind::Name(RenameMode::From));

#[test]
fn each_notice_points_to_a_folder() {
    let root = TempDir::new().unwrap();
    fs::create_dir(root.path().join("veio")).unwrap();
    fs::write(root.path().join("arquivo"), "").unwrap();
    let cases: [(EventKind, &str, Changes); 7] = [
        (FILE, "a/b/x", changes(&["a/b"], &[])),
        (FOLDER, "a/b", changes(&["a"], &["a/b"])),
        (REMOVED, "a/x", changes(&["a"], &[])),
        (CHANGED, "x", changes(&[""], &[])),
        (FROM, "a/x", changes(&["a"], &[])),
        (TO, "veio", changes(&[""], &["veio"])),
        (TO, "arquivo", changes(&[""], &[])),
    ];
    for (kind, path, expected) in cases {
        let found = after(root.path(), &[(kind, path)]);
        assert_eq!(found.changes, expected, "{kind:?} {path}");
        assert!(!found.lost && !found.stopped);
    }
}

#[test]
fn a_folder_that_will_be_read_covers_what_is_inside() {
    let root = TempDir::new().unwrap();
    let events = [
        (FILE, "a/b/x"),
        (FOLDER, "a/b/c"),
        (FILE, "a-b/x"),
        (FOLDER, "a"),
        (FILE, "a/b/y"),
        (FOLDER, "a/d"),
    ];
    let found = after(root.path(), &events);
    assert_eq!(found.changes, changes(&["", "a-b"], &["a"]));
}

#[test]
fn the_folder_of_a_change_does_not_count_as_another() {
    let root = TempDir::new().unwrap();
    let found = after(root.path(), &[(CHANGED, "a/b/x"), (CHANGED, "a/b")]);
    assert_eq!(found.changes, changes(&["a/b"], &[]));
}

#[test]
fn a_rename_with_both_names_is_two_changes() {
    let root = TempDir::new().unwrap();
    fs::create_dir_all(root.path().join("b/novo")).unwrap();
    let mut waiting = Waiting::new(root.path().into());
    let kind = EventKind::Modify(ModifyKind::Name(RenameMode::Both));
    let event = Event::new(kind)
        .add_path(root.path().join("a/velho"))
        .add_path(root.path().join("b/novo"));
    waiting.receive(&event);
    assert_eq!(waiting.notices.changes, changes(&["a", "b"], &["b/novo"]));
}

#[test]
fn too_many_folders_are_the_same_as_losing_notices() {
    let mut waiting = Waiting::new("/r".into());
    let event = |index: usize| Event::new(FILE).add_path(format!("/r/{index}/x").into());
    for index in 0..Changes::LIMIT {
        waiting.receive(&event(index));
    }
    assert!(!waiting.notices.lost);
    assert_eq!(waiting.notices.changes.len(), Changes::LIMIT);
    waiting.receive(&event(Changes::LIMIT));
    waiting.receive(&event(0));
    let expected = Notices {
        lost: true,
        ..Notices::default()
    };
    assert_eq!(waiting.notices, expected);
}

#[test]
fn a_lost_notice_and_an_error_are_never_hidden() {
    let waiting = Arc::new(Mutex::new(Waiting::new("/r".into())));
    let mut receiver = Receiver(Arc::clone(&waiting));
    receiver.handle_event(Ok(Event::new(FILE).add_path("/r/a/x".into())));
    receiver.handle_event(Ok(Event::new(EventKind::Other).set_flag(Flag::Rescan)));
    assert!(lock(&waiting).notices.lost);
    assert!(lock(&waiting).notices.changes.is_empty());
    receiver.handle_event(Err(notify::Error::generic("disco")));
    assert!(lock(&waiting).notices.stopped);
}

#[test]
fn losing_the_root_stops_the_notices() {
    assert!(after(Path::new("/r"), &[(REMOVED, "")]).stopped);
    assert!(!after(Path::new("/r"), &[(CHANGED, "")]).stopped);
}

/// Espera até que `done` valha.
#[track_caller]
fn wait(mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(10), "demorou demais");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_system_reports_a_new_file() {
    let root = TempDir::new().unwrap();
    let watch = Watch::new(root.path()).unwrap();
    assert!(!watch.has_notices());
    fs::write(root.path().join("x"), "1").unwrap();
    wait(|| watch.take().changes.listings.contains(&ItemPath::root()));
}

#[test]
fn another_folder_in_the_same_place_is_noticed() {
    let parent = TempDir::new().unwrap();
    let root = parent.path().join("raiz");
    fs::create_dir(&root).unwrap();
    let watch = Watch::new(&root).unwrap();
    assert!(watch.anchor().is_in_place());
    fs::rename(&root, parent.path().join("outro nome")).unwrap();
    assert!(!watch.anchor().is_in_place());
    fs::create_dir(&root).unwrap();
    assert!(!watch.anchor().is_in_place());
}

#[test]
fn a_removed_root_stops_the_notices() {
    let parent = TempDir::new().unwrap();
    let root = parent.path().join("raiz");
    fs::create_dir(&root).unwrap();
    let watch = Watch::new(&root).unwrap();
    fs::remove_dir(&root).unwrap();
    wait(|| watch.take().stopped);
    // Continua valendo até uma leitura nova.
    assert!(watch.take().stopped);
}

#[test]
fn a_missing_folder_cannot_be_followed() {
    let root = TempDir::new().unwrap();
    let missing = Watch::new(&root.path().join("nada"));
    assert!(matches!(missing, Err(WatchError::Root(_))));
}

/// No Linux, uma pasta só é acompanhada enquanto aparece.
#[test]
#[cfg(target_os = "linux")]
fn only_the_folders_shown_are_followed() {
    let root = TempDir::new().unwrap();
    for name in ["a", "b"] {
        fs::create_dir(root.path().join(name)).unwrap();
    }
    let mut watch = Watch::new(root.path()).unwrap();
    watch.show([at("a")]);
    // Pode ter mudado antes de aparecer.
    assert_eq!(watch.take().changes, changes(&["a"], &[]));
    fs::write(root.path().join("b/x"), "").unwrap();
    fs::write(root.path().join("a/x"), "").unwrap();
    wait(|| watch.has_notices());
    assert_eq!(watch.take().changes, changes(&["a"], &[]));
    watch.show([at("b")]);
    assert_eq!(watch.take().changes, changes(&["b"], &[]));
    fs::write(root.path().join("a/y"), "").unwrap();
    fs::write(root.path().join("b/y"), "").unwrap();
    wait(|| watch.has_notices());
    assert_eq!(watch.take().changes, changes(&["b"], &[]));
}
