use super::{CHECK, Following, MAX_REST, MIN_REST, TICK};
use crate::reader::{Reader, tests::reader};
use gpui_kit::{Entity, TestAppContext};
use hectare_core::{ByteSize, ItemPath};
use hectare_scan::Changes;
use hectare_session::{Content, Session};
use std::{
    fs, thread,
    time::{Duration, Instant},
};
use tempfile::TempDir;

/// Quanto esperar por um aviso do sistema. Em geral chega em milissegundos.
const LIMIT: Duration = Duration::from_secs(20);

struct Opened {
    /// Contém a pasta lida, para que ela possa mudar de nome.
    around: TempDir,
    session: Entity<Session>,
    reader: Entity<Reader>,
}

impl Opened {
    fn new(follow: bool, cx: &mut TestAppContext) -> Self {
        let around = tempfile::tempdir().unwrap();
        let folder = around.path().join("lida");
        fs::create_dir_all(folder.join("fotos/mar")).unwrap();
        fs::write(folder.join("fotos/um"), [0; 9000]).unwrap();
        fs::write(folder.join("texto"), [0; 5000]).unwrap();
        let (session, reader) = reader(cx);
        reader.update(cx, |reader, cx| {
            reader.preferences.follow = follow;
            reader.read(folder, cx);
        });
        cx.run_until_parked();
        Self {
            around,
            session,
            reader,
        }
    }

    fn write(&self, name: &str, size: usize) {
        fs::write(self.around.path().join("lida").join(name), vec![0; size]).unwrap();
    }

    fn size(&self, names: &[&str], cx: &TestAppContext) -> Option<ByteSize> {
        self.session.read_with(cx, |session, _| {
            let Content::Ready(tree) = session.content() else {
                return None;
            };
            let id = tree.find(&path(names))?;
            Some(tree.get(id)?.logical())
        })
    }

    fn following(&self, cx: &TestAppContext) -> Following {
        self.reader.read_with(cx, |reader, _| reader.following())
    }

    /// Deixa o tempo passar até algo acontecer.
    fn wait(&self, cx: &TestAppContext, done: impl Fn(&Self, &TestAppContext) -> bool) {
        let start = Instant::now();
        while !done(self, cx) {
            assert!(start.elapsed() < LIMIT, "não aconteceu");
            thread::sleep(Duration::from_millis(10));
            cx.executor().advance_clock(TICK);
            cx.run_until_parked();
        }
    }

    /// Deixa passar tempo suficiente para um aviso chegar e ser atendido.
    fn pause(&self, cx: &TestAppContext) {
        for _ in 0..20 {
            thread::sleep(Duration::from_millis(10));
            cx.executor().advance_clock(TICK);
            cx.run_until_parked();
        }
    }
}

fn path(names: &[&str]) -> ItemPath {
    names.iter().map(|name| name.as_bytes()).collect()
}

fn bytes(size: u64) -> Option<ByteSize> {
    Some(ByteSize::new(size))
}

#[gpui_kit::test]
fn what_changes_on_disk_reaches_the_screen(cx: &mut TestAppContext) {
    let opened = Opened::new(true, cx);
    assert_eq!(opened.following(cx), Following::On);
    let (photos, sea) = (path(&["fotos"]), path(&["fotos", "mar"]));
    opened.session.update(cx, |session, cx| {
        session.enter(photos.clone(), cx);
        session.select(Some(sea.clone()), cx);
        session.add_to_cleanup([sea.clone()], cx);
    });
    opened.write("fotos/dois", 70);
    opened.write("texto", 1);
    opened.wait(cx, |opened, cx| {
        opened.size(&["fotos", "dois"], cx) == bytes(70) && opened.size(&["texto"], cx) == bytes(1)
    });
    // O que a pessoa abriu e escolheu fica como estava.
    opened.session.read_with(cx, |session, _| {
        assert_eq!(session.folder(), &photos);
        assert_eq!(session.selected(), Some(&sea));
        assert_eq!(session.cleanup().len(), 1);
        assert!(session.can_clean());
    });
    fs::remove_dir(opened.around.path().join("lida/fotos/mar")).unwrap();
    opened.wait(cx, |opened, cx| {
        opened.size(&["fotos", "mar"], cx).is_none()
    });
    opened.session.read_with(cx, |session, _| {
        assert_eq!(session.selected(), None);
        assert!(session.cleanup().is_empty());
    });
}

#[gpui_kit::test]
fn when_off_only_what_was_asked_is_read(cx: &mut TestAppContext) {
    let opened = Opened::new(false, cx);
    assert_eq!(opened.following(cx), Following::Off);
    opened.write("texto", 1);
    opened.write("fotos/dois", 70);
    opened.pause(cx);
    assert_eq!(opened.size(&["fotos", "dois"], cx), None);
    opened.reader.update(cx, |reader, cx| {
        reader.reread(path(&["fotos"]), cx);
        assert!(reader.live.rereading.is_some());
        // Uma releitura rápida nem mostra o andamento.
        assert!(reader.shown_progress(cx).is_none());
        reader.refresh_asked(cx);
        let shown = reader.shown_progress(cx).unwrap();
        assert_eq!(shown.name.as_ref(), "fotos");
    });
    cx.run_until_parked();
    assert_eq!(opened.size(&["fotos", "dois"], cx), bytes(70));
    assert_eq!(opened.size(&["texto"], cx), bytes(5000), "não foi pedido");
}

#[gpui_kit::test]
fn turning_it_on_catches_up_and_turning_it_off_stops(cx: &mut TestAppContext) {
    let opened = Opened::new(false, cx);
    opened.write("texto", 1);
    opened
        .reader
        .update(cx, |reader, cx| reader.set_follow(true, cx));
    opened.wait(cx, |opened, cx| opened.size(&["texto"], cx) == bytes(1));
    assert_eq!(opened.following(cx), Following::On);
    opened
        .reader
        .update(cx, |reader, cx| reader.set_follow(false, cx));
    assert_eq!(opened.following(cx), Following::Off);
    opened.write("texto", 2);
    opened.pause(cx);
    assert_eq!(opened.size(&["texto"], cx), bytes(1));
}

#[gpui_kit::test]
fn nothing_changes_during_a_cleanup(cx: &mut TestAppContext) {
    let opened = Opened::new(true, cx);
    opened.reader.update(cx, |reader, cx| reader.hold(true, cx));
    opened.write("texto", 1);
    opened.pause(cx);
    assert_eq!(opened.size(&["texto"], cx), bytes(5000));
    opened
        .reader
        .update(cx, |reader, cx| reader.hold(false, cx));
    opened.wait(cx, |opened, cx| opened.size(&["texto"], cx) == bytes(1));

    // A limpeza também pode começar no meio de uma releitura.
    opened.write("texto", 2);
    opened.reader.update(cx, |reader, cx| {
        reader.reread(ItemPath::root(), cx);
        assert!(reader.live.rereading.is_some());
        reader.hold(true, cx);
    });
    opened.pause(cx);
    assert_eq!(opened.size(&["texto"], cx), bytes(1));
    opened
        .reader
        .update(cx, |reader, cx| reader.hold(false, cx));
    opened.wait(cx, |opened, cx| opened.size(&["texto"], cx) == bytes(2));
}

#[gpui_kit::test]
fn too_many_changes_pause_until_the_next_reading(cx: &mut TestAppContext) {
    let opened = Opened::new(true, cx);
    opened.reader.update(cx, |reader, cx| {
        reader.hold(true, cx);
        let folders = (0..=Changes::LIMIT).map(|number| path(&[&number.to_string()]));
        reader.live.waiting.listings.extend(folders);
    });
    opened.write("texto", 1);
    opened.wait(cx, |opened, cx| opened.following(cx) == Following::Paused);
    opened.reader.update(cx, |reader, cx| {
        reader.hold(false, cx);
        assert!(reader.live.waiting.is_empty());
        reader.read_again(cx);
        assert_eq!(reader.following(), Following::Off);
    });
    cx.run_until_parked();
    assert_eq!(opened.following(cx), Following::On);
    assert_eq!(opened.size(&["texto"], cx), bytes(1));
}

#[gpui_kit::test]
fn a_place_that_is_gone_turns_the_cleanup_off_until_it_is_back(cx: &mut TestAppContext) {
    let opened = Opened::new(true, cx);
    let (place, away) = (
        opened.around.path().join("lida"),
        opened.around.path().join("longe"),
    );
    fs::rename(&place, &away).unwrap();
    let lost = Following::Lost { is_disk: false };
    opened.wait(cx, |opened, cx| opened.following(cx) == lost);
    let can_clean = |cx: &TestAppContext| {
        opened
            .session
            .read_with(cx, |session, _| session.can_clean())
    };
    assert!(!can_clean(cx));
    assert_eq!(opened.size(&["texto"], cx), bytes(5000), "continua na tela");

    // Outra pasta com o mesmo nome não é ela.
    fs::create_dir(&place).unwrap();
    cx.executor().advance_clock(CHECK);
    opened.pause(cx);
    assert_eq!(opened.following(cx), lost);

    fs::remove_dir(&place).unwrap();
    fs::write(away.join("texto"), [0; 3]).unwrap();
    fs::rename(&away, &place).unwrap();
    opened.wait(cx, |opened, cx| opened.size(&["texto"], cx) == bytes(3));
    assert_eq!(opened.following(cx), Following::On);
    assert!(can_clean(cx));
}

#[gpui_kit::test]
fn a_cancelled_reading_is_not_followed(cx: &mut TestAppContext) {
    let opened = Opened::new(true, cx);
    opened.reader.update(cx, |reader, cx| {
        reader.read_again(cx);
        reader.cancel(cx);
    });
    cx.run_until_parked();
    assert_eq!(opened.following(cx), Following::Off);
}

#[gpui_kit::test]
fn it_rests_between_two_updates(cx: &mut TestAppContext) {
    let opened = Opened::new(false, cx);
    // Sem o relógio de verdade no meio: quem pede é o teste.
    let ask = |is_new: bool, cx: &mut TestAppContext| {
        opened.reader.update(cx, |reader, cx| {
            if is_new {
                let everything = Changes::folder(ItemPath::root());
                reader.live.waiting.extend(everything);
            }
            reader.reread_waiting(cx);
        });
        cx.run_until_parked();
        opened
            .reader
            .read_with(cx, |reader, _| reader.live.waiting.is_empty())
    };
    assert!(ask(true, cx));
    assert!(!ask(true, cx));
    cx.executor().advance_clock(MIN_REST - TICK);
    assert!(!ask(false, cx));
    cx.executor().advance_clock(MAX_REST);
    assert!(ask(false, cx));
}
