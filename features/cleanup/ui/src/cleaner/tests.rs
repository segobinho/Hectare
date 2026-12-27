//! A tela inteira, com arquivos inventados em uma pasta temporária. Nenhum teste
//! usa a Lixeira de verdade.

use super::{Cleaner, Stage};
use crate::bind_keys;
use gpui_kit::{
    AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext, component::Root,
    px, size, test::TestWindowExt as _,
};
use hectare_core::{Batch, ByteSize, Item, ItemPath, Timestamp, Tree, TreeBuilder};
use hectare_design::{Design, Language, Library, Look, Mode, Zoom};
use hectare_ops::{Method, Reason};
use hectare_session::{Place, Session};
use std::{fs, path::Path, sync::Arc, time::UNIX_EPOCH};
use tempfile::TempDir;

fn address(path: &str) -> ItemPath {
    path.split('/').fold(ItemPath::root(), |folder, name| {
        folder.child(name.as_bytes())
    })
}

fn folder(files: &[&str]) -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    for file in files {
        let path = folder.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, file).unwrap();
    }
    folder
}

fn read(root: &Path) -> Tree {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let ids = builder.dir_ids();
    let mut pending = vec![(builder.root_dir(), root.to_owned())];
    while let Some((dir, path)) = pending.pop() {
        let mut batch = Batch::new(dir);
        for child in fs::read_dir(&path).unwrap() {
            let child = child.unwrap();
            let data = child.metadata().unwrap();
            let item = if data.is_dir() {
                let id = ids.next().unwrap();
                pending.push((id, child.path()));
                Item::dir(id)
            } else {
                let size = ByteSize::new(data.len());
                let modified = data.modified().unwrap().duration_since(UNIX_EPOCH);
                let modified = Timestamp::from_unix(modified.unwrap().as_secs() as i64);
                Item::file(size, size).with_modified(modified)
            };
            batch
                .push(child.file_name().as_encoded_bytes(), item)
                .unwrap();
        }
        builder.add(&batch).unwrap();
    }
    builder.finish().unwrap()
}

fn open<'a>(
    data: &TempDir,
    items: &[&str],
    cx: &'a mut TestAppContext,
) -> (Entity<Cleaner>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        bind_keys(cx);
        let look = Look {
            theme: "aerial".into(),
            mode: Mode::Dark,
            zoom: Zoom::Normal,
            language: Language::Portuguese,
            animations: Some(false),
        };
        Design::apply(look, Library::load(None), cx);
    });
    let tree = Arc::new(read(data.path()));
    let place = Place {
        path: data.path().to_owned(),
        name: "Dados".into(),
    };
    let own = vec![data.path().join("proprio")];
    let items: Vec<_> = items.iter().map(|item| address(item)).collect();
    let (root, cx) = cx.add_window_view(|window, cx| {
        let session = cx.new(|_| Session::default());
        session.update(cx, |session, cx| {
            let reading = session.start(place, cx);
            session.show_tree(reading, tree, cx);
        });
        let cleaner = cx.new(|cx| Cleaner::new(session, own, window, cx));
        window.focus(&cleaner.focus_handle(cx), cx);
        Root::new(cleaner, window, cx)
    });
    let cleaner: Entity<Cleaner> =
        root.read_with(cx, |root, _| root.view().clone().downcast().unwrap());
    cx.simulate_resize(size(px(1100.), px(700.)));
    settle(cx);
    cleaner.update(cx, |cleaner, cx| cleaner.add(&items, cx));
    settle(cx);
    (cleaner, cx)
}

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| window.render_frame(cx));
    }
}

fn click(id: &'static str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.click(id, cx));
    settle(cx);
}

fn press(key: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.press(key, cx));
    settle(cx);
}

fn listed(cleaner: &Entity<Cleaner>, cx: &VisualTestContext) -> Vec<(ItemPath, bool)> {
    cleaner.read_with(cx, |cleaner, cx| {
        let list = cleaner.session.read(cx).cleanup();
        list.iter()
            .map(|(item, checked)| (item.clone(), checked))
            .collect()
    })
}

fn is_asking(cleaner: &Entity<Cleaner>, cx: &VisualTestContext) -> bool {
    cleaner.read_with(cx, |cleaner, _| {
        matches!(cleaner.stage, Stage::Asking { .. })
    })
}

#[gpui_kit::test]
fn protected_items_do_not_enter_the_list(cx: &mut TestAppContext) {
    let data = folder(&["a", "proprio/b"]);
    let (cleaner, cx) = open(&data, &["a", "proprio", "proprio/b"], cx);
    assert_eq!(listed(&cleaner, cx), [(address("a"), true)]);
    assert!(cleaner.read_with(cx, |cleaner, _| cleaner.refused.is_some()));
    // O próximo pedido que dá certo tira o aviso.
    cleaner.update(cx, |cleaner, cx| cleaner.add(&[address("a")], cx));
    assert!(cleaner.read_with(cx, |cleaner, _| cleaner.refused.is_none()));
}

#[gpui_kit::test]
fn the_keyboard_changes_the_list(cx: &mut TestAppContext) {
    let data = folder(&["um", "dois!", "tres!!"]);
    let (cleaner, cx) = open(&data, &["um", "dois!", "tres!!"], cx);
    // Da maior para a menor: `tres!!`, `dois!`, `um`.
    press("down", cx);
    press("space", cx);
    assert_eq!(cleaner.read_with(cx, |cleaner, _| cleaner.chosen.1), 2);
    press("delete", cx);
    press("delete", cx);
    assert_eq!(listed(&cleaner, cx), [(address("um"), true)]);
    // Tirar da lista não apaga nada.
    assert_eq!(fs::read_dir(data.path()).unwrap().count(), 3);
}

#[gpui_kit::test]
fn deleting_needs_the_checkbox(cx: &mut TestAppContext) {
    let data = folder(&["a/1", "a/2", "b", "fica"]);
    let (cleaner, cx) = open(&data, &["a", "b"], cx);
    click("delete", cx);
    assert!(is_asking(&cleaner, cx));
    // Sem marcar que entendeu, nada apaga.
    click("confirm-cleanup", cx);
    cleaner.update(cx, Cleaner::confirm);
    settle(cx);
    assert!(is_asking(&cleaner, cx));
    // O foco começa na caixa. O Enter pode marcá-la, mas não confirma.
    press("enter", cx);
    press("enter", cx);
    press("enter", cx);
    assert!(data.path().join("b").exists() && data.path().join("a/1").exists());
}

#[gpui_kit::test]
fn what_is_deleted_leaves_the_screen(cx: &mut TestAppContext) {
    let data = folder(&["a/1", "a/2", "b", "fica"]);
    let (cleaner, cx) = open(&data, &["a", "b"], cx);
    click("delete", cx);
    click("understood", cx);
    click("confirm-cleanup", cx);
    let left: Vec<_> = fs::read_dir(data.path())
        .unwrap()
        .map(|item| item.unwrap().file_name())
        .collect();
    assert_eq!(left, ["fica"]);
    cleaner.read_with(cx, |cleaner, cx| {
        let Stage::Done(report) = &cleaner.stage else {
            panic!("a limpeza não terminou");
        };
        assert_eq!((report.gone, report.left, report.missing), (2, 0, 0));
        assert_eq!(report.freed, ByteSize::new(7));
        let session = cleaner.session.read(cx);
        assert!(session.cleanup().is_empty());
        let hectare_session::Content::Ready(tree) = session.content() else {
            panic!("a árvore sumiu");
        };
        assert_eq!(tree.root().disk(), ByteSize::new(4));
    });
}

#[gpui_kit::test]
fn escape_and_cancel_go_back_to_the_list(cx: &mut TestAppContext) {
    let data = folder(&["a"]);
    let (cleaner, cx) = open(&data, &["a"], cx);
    for leave in ["escape", "cancel"] {
        click("delete", cx);
        assert!(is_asking(&cleaner, cx));
        click("understood", cx);
        if leave == "escape" {
            press("escape", cx);
        } else {
            click("cancel-cleanup", cx);
        }
        assert!(cleaner.read_with(cx, |cleaner, _| cleaner.can_leave()));
        assert!(data.path().join("a").exists());
    }
    // Na próxima vez, é preciso marcar de novo.
    click("delete", cx);
    assert!(!cleaner.read_with(cx, |cleaner, _| cleaner.is_understood()));
}

#[gpui_kit::test]
fn a_file_that_changed_stays_and_is_explained(cx: &mut TestAppContext) {
    let data = folder(&["a", "b"]);
    let (cleaner, cx) = open(&data, &["a"], cx);
    fs::write(data.path().join("a"), "outro conteúdo").unwrap();
    // Nada pode sair, então nem pergunta.
    click("delete", cx);
    cleaner.read_with(cx, |cleaner, cx| {
        let Stage::Done(report) = &cleaner.stage else {
            panic!("faltou o resultado");
        };
        assert_eq!((report.gone, report.left), (0, 1));
        let rows = cleaner.left.read(cx).rows(cx);
        assert_eq!(rows[0].reason, Some(Reason::Changed));
    });
    assert!(data.path().join("a").exists());
    assert_eq!(listed(&cleaner, cx).len(), 1);
    click("back-to-list", cx);
    assert!(cleaner.read_with(cx, |cleaner, _| cleaner.can_leave()));
}

#[gpui_kit::test]
fn unchecked_items_stay(cx: &mut TestAppContext) {
    let data = folder(&["a", "b"]);
    let (cleaner, cx) = open(&data, &["a", "b"], cx);
    cleaner.update(cx, |cleaner, cx| {
        cleaner.session.update(cx, |session, cx| {
            session.check_for_cleanup(&address("a"), false, cx);
        });
    });
    settle(cx);
    click("delete", cx);
    click("understood", cx);
    click("confirm-cleanup", cx);
    assert!(data.path().join("a").exists() && !data.path().join("b").exists());
    assert_eq!(listed(&cleaner, cx), [(address("a"), false)]);
}

#[gpui_kit::test]
fn a_new_reading_blocks_the_cleanup(cx: &mut TestAppContext) {
    let data = folder(&["a"]);
    let (cleaner, cx) = open(&data, &["a"], cx);
    cleaner.update(cx, |cleaner, cx| {
        cleaner.session.update(cx, |session, cx| {
            let place = session.place().unwrap().clone();
            session.start(place, cx);
        });
    });
    settle(cx);
    cleaner.update_in(cx, |cleaner, window, cx| {
        cleaner.start(Method::Delete, window, cx);
        assert!(cleaner.can_leave() && !cleaner.is_busy());
    });
}

#[cfg(windows)]
#[gpui_kit::test]
fn a_folder_with_an_open_file_loses_only_the_rest(cx: &mut TestAppContext) {
    use std::os::windows::fs::OpenOptionsExt as _;
    let data = folder(&["a/aberto", "a/outro"]);
    let (cleaner, cx) = open(&data, &["a"], cx);
    // Como a maioria dos programas, não deixa apagar o que está usando.
    let used = fs::File::options()
        .read(true)
        .share_mode(1)
        .open(data.path().join("a/aberto"))
        .unwrap();
    click("delete", cx);
    click("understood", cx);
    click("confirm-cleanup", cx);
    drop(used);
    assert!(data.path().join("a/aberto").exists());
    assert!(!data.path().join("a/outro").exists());
    cleaner.read_with(cx, |cleaner, cx| {
        let Stage::Done(report) = &cleaner.stage else {
            panic!("faltou o resultado");
        };
        assert_eq!((report.gone, report.left, report.partial), (0, 1, 1));
        assert_eq!(report.freed, ByteSize::new(7));
        let rows = cleaner.left.read(cx).rows(cx);
        assert_eq!(rows[0].reason, Some(Reason::InUse));
        assert_eq!(rows[0].size, ByteSize::new(8));
    });
}
