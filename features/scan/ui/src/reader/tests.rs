use super::{FailureReason, Following, Reader, ReaderEvent};
use crate::ReadingPreferences;
use gpui_kit::{AppContext as _, Entity, TestAppContext};
use hectare_core::{ByteSize, ItemPath, Timestamp};
use hectare_design::{Design, Language, Library, Look};
use hectare_session::{Content, DiskSpace, Session};
use hectare_testkit::nested::{file, tree};
use std::{cell::RefCell, fs, rc::Rc, sync::Arc};
use tempfile::TempDir;

/// Pasta com `fotos/mar` e `texto`.
fn folder() -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir(folder.path().join("fotos")).unwrap();
    fs::write(folder.path().join("fotos/mar"), [0; 9000]).unwrap();
    fs::write(folder.path().join("texto"), [0; 5000]).unwrap();
    folder
}

pub(super) fn reader(cx: &mut TestAppContext) -> (Entity<Session>, Entity<Reader>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let look = Look {
            language: Language::Portuguese,
            ..Look::default()
        };
        Design::apply(look, Library::load(None), cx);
        let session = cx.new(|_| Session::default());
        let preferences = ReadingPreferences::default();
        let reader = cx.new(|cx| Reader::new(session.clone(), preferences, cx));
        (session, reader)
    })
}

/// Quantidade de itens da árvore na tela, se a leitura terminou.
fn items(session: &Entity<Session>, cx: &TestAppContext) -> Option<u32> {
    session.read_with(cx, |session, _| match session.content() {
        Content::Ready(tree) => Some(tree.root().file_count() + tree.root().dir_count()),
        Content::Empty | Content::Live(_) => None,
    })
}

#[gpui_kit::test]
fn shows_the_folder_and_remembers_it(cx: &mut TestAppContext) {
    let folder = folder();
    let (session, reader) = reader(cx);
    let events = Rc::new(RefCell::new(Vec::new()));
    let _subscription = cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&reader, move |_, event, _| events.borrow_mut().push(*event))
    });
    reader.update(cx, |reader, cx| {
        reader.read(folder.path().to_owned(), cx);
        assert!(reader.is_reading());
        assert!(reader.outcome().is_none());
    });
    cx.run_until_parked();
    assert_eq!(items(&session, cx), Some(3));
    reader.read_with(cx, |reader, _| {
        assert!(!reader.is_reading());
        assert_eq!(reader.issue_count(), 0);
        let recent = &reader.preferences().recent;
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].path, folder.path());
        assert!(recent[0].disk > 0);
        assert_eq!(recent[0].days(), 0);
    });
    let events = events.borrow();
    assert_eq!(
        *events,
        [ReaderEvent::Started, ReaderEvent::PreferencesChanged]
    );
}

#[gpui_kit::test]
fn cancelling_keeps_what_was_read_and_is_not_remembered(cx: &mut TestAppContext) {
    let folder = folder();
    let (session, reader) = reader(cx);
    reader.update(cx, |reader, cx| {
        reader.read(folder.path().to_owned(), cx);
        reader.cancel(cx);
        assert!(reader.is_cancelling());
    });
    cx.run_until_parked();
    assert!(items(&session, cx).is_some());
    reader.read_with(cx, |reader, _| {
        assert!(!reader.is_reading());
        assert!(reader.outcome().unwrap().is_cancelled);
        assert!(reader.preferences().recent.is_empty());
    });
}

#[gpui_kit::test]
fn a_slow_disk_does_not_hold_the_screen_after_cancelling(cx: &mut TestAppContext) {
    let folder = folder();
    let (session, reader) = reader(cx);
    reader.update(cx, |reader, cx| {
        reader.read(folder.path().to_owned(), cx);
        reader.cancel(cx);
        // O disco ainda não respondeu.
        let reading = reader.run.as_ref().unwrap().reading;
        reader.stop_waiting(reading, cx);
        assert!(!reader.is_reading());
        assert!(reader.was_cancelled());
        assert!(reader.shown_progress(cx).is_none());
        assert!(reader.outcome().is_none());
    });
    assert_eq!(items(&session, cx), None);
    // O resultado chega depois.
    cx.run_until_parked();
    assert!(items(&session, cx).is_some());
    reader.read_with(cx, |reader, _| assert!(reader.was_cancelled()));
}

#[gpui_kit::test]
fn the_wait_of_a_cancelled_reading_does_not_reach_the_next(cx: &mut TestAppContext) {
    let folder = folder();
    let (_session, reader) = reader(cx);
    reader.update(cx, |reader, cx| {
        reader.read(folder.path().to_owned(), cx);
        let old = reader.run.as_ref().unwrap().reading;
        reader.read(folder.path().to_owned(), cx);
        reader.stop_waiting(old, cx);
        assert!(reader.is_reading());
        assert!(!reader.was_cancelled());
    });
}

#[gpui_kit::test]
fn another_reading_takes_the_place_of_the_first(cx: &mut TestAppContext) {
    let (first, second) = (folder(), tempfile::tempdir().unwrap());
    let (session, reader) = reader(cx);
    let old = reader.update(cx, |reader, cx| {
        reader.read(first.path().to_owned(), cx);
        let old = reader.run.as_ref().unwrap().control.clone();
        reader.read(second.path().to_owned(), cx);
        old
    });
    assert!(old.is_cancelled());
    cx.run_until_parked();
    assert_eq!(items(&session, cx), Some(0));
    reader.read_with(cx, |reader, _| {
        assert_eq!(reader.preferences().recent.len(), 1);
        assert!(!reader.outcome().unwrap().is_cancelled);
    });
}

#[gpui_kit::test]
fn closing_the_window_cancels_the_reading(cx: &mut TestAppContext) {
    let folder = folder();
    let (_session, reader) = reader(cx);
    let control = reader.update(cx, |reader, cx| {
        reader.read(folder.path().to_owned(), cx);
        reader.run.as_ref().unwrap().control.clone()
    });
    assert!(!control.is_cancelled());
    cx.update(|_| drop(reader));
    cx.run_until_parked();
    assert!(control.is_cancelled());
}

#[gpui_kit::test]
fn a_missing_folder_is_explained_and_can_be_tried_again(cx: &mut TestAppContext) {
    let folder = folder();
    let missing = folder.path().join("nova");
    let (session, reader) = reader(cx);
    reader.update(cx, |reader, cx| reader.read(missing.clone(), cx));
    cx.run_until_parked();
    session.read_with(cx, |session, _| {
        assert!(matches!(session.content(), Content::Empty));
    });
    reader.update(cx, |reader, cx| {
        assert_eq!(reader.failure().unwrap().reason, FailureReason::Missing);
        fs::create_dir(&missing).unwrap();
        reader.read_again(cx);
    });
    cx.run_until_parked();
    assert_eq!(items(&session, cx), Some(0));
    assert!(reader.read_with(cx, |reader, _| reader.failure().is_none()));
}

#[gpui_kit::test]
fn a_file_is_not_a_place_to_read(cx: &mut TestAppContext) {
    let folder = folder();
    let (_session, reader) = reader(cx);
    reader.update(cx, |reader, cx| {
        reader.read(folder.path().join("texto"), cx)
    });
    cx.run_until_parked();
    let reason = reader.read_with(cx, |reader, _| reader.failure().unwrap().reason);
    assert_eq!(reason, FailureReason::NotFolder);
}

#[gpui_kit::test]
fn a_place_that_vanished_keeps_the_last_reading(cx: &mut TestAppContext) {
    let folder = folder();
    let (session, reader) = reader(cx);
    let photos = folder.path().join("fotos");
    reader.update(cx, |reader, cx| reader.read(photos.clone(), cx));
    cx.run_until_parked();
    fs::remove_dir_all(&photos).unwrap();
    reader.update(cx, Reader::read_again);
    cx.run_until_parked();
    assert_eq!(items(&session, cx), Some(1));
    reader.read_with(cx, |reader, _| {
        assert!(reader.failure().is_some());
        // Os avisos da leitura que está na tela continuam valendo.
        assert!(reader.outcome().is_some());
    });
}

#[gpui_kit::test]
fn ignored_folders_apply_from_the_next_reading(cx: &mut TestAppContext) {
    let folder = folder();
    let (session, reader) = reader(cx);
    reader.update(cx, |reader, cx| {
        reader.change_preferences(cx, |preferences| {
            preferences.ignored.push(folder.path().join("fotos"));
        });
        reader.read(folder.path().to_owned(), cx);
    });
    cx.run_until_parked();
    assert_eq!(items(&session, cx), Some(2));
    session.read_with(cx, |session, _| {
        let Content::Ready(tree) = session.content() else {
            panic!("a leitura não terminou");
        };
        let photos = tree.find(&ItemPath::root().child(b"fotos")).unwrap();
        assert!(tree.get(photos).unwrap().is_ignored());
    });
}

#[gpui_kit::test]
fn a_reading_brings_the_chart_of_the_open_folder(cx: &mut TestAppContext) {
    let folder = folder();
    let (session, reader) = reader(cx);
    reader.update(cx, |reader, cx| reader.read(folder.path().to_owned(), cx));
    let asked = |cx: &TestAppContext| {
        reader.read_with(cx, |reader, _| {
            let run = reader.run.as_ref().unwrap();
            run.control.outlined()
        })
    };
    assert_eq!(asked(cx), Some(ItemPath::root()));
    let photos = ItemPath::root().child(b"fotos");
    session.update(cx, |session, cx| session.enter(photos.clone(), cx));
    // Sem deixar a leitura andar, só o aviso da sessão chega ao leitor.
    cx.update(|_| ());
    assert_eq!(asked(cx), Some(photos));
}

#[gpui_kit::test]
fn a_saved_reading_stops_everything_and_follows_nothing(cx: &mut TestAppContext) {
    let folder = folder();
    let (session, reader) = reader(cx);
    let tree = Arc::new(tree(&[file("antigo", 7)]).unwrap());
    let taken = Timestamp::from_unix(1_000_000_000).unwrap();
    let space = DiskSpace {
        total: ByteSize::new(100),
        free: ByteSize::new(40),
    };
    reader.update(cx, |reader, cx| {
        reader.read(folder.path().to_owned(), cx);
        let path = folder.path().to_owned();
        reader.show_saved(path, tree.clone(), taken, Some(space), cx);
        assert!(!reader.is_reading());
        assert_eq!(reader.date(), taken);
        // Nenhum destes pedidos pode misturar o disco de agora com o antigo.
        reader.set_follow(true, cx);
        reader.reread(ItemPath::root(), cx);
        reader.refresh_disks(cx);
    });
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(20));
    cx.run_until_parked();
    session.read_with(cx, |session, _| {
        assert!(matches!(session.content(), Content::Ready(shown) if Arc::ptr_eq(shown, &tree)));
        assert_eq!(session.taken(), Some(taken));
        assert_eq!(session.disk(), Some(space));
    });
    reader.read_with(cx, |reader, _| {
        assert_eq!(reader.following(), Following::Off)
    });

    // "Ler agora" volta ao disco.
    reader.update(cx, Reader::read_again);
    cx.run_until_parked();
    assert_eq!(items(&session, cx), Some(3));
    session.read_with(cx, |session, _| assert_eq!(session.taken(), None));
}
