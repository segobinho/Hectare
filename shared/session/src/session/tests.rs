use super::{Content, Place, Session, Sort};
use gpui_kit::{AppContext as _, Entity, TestAppContext};
use hectare_core::{
    Batch, ByteSize, Direction, Item, ItemPath, Preview, SortKey, Timestamp, TreeBuilder,
};
use std::{path::PathBuf, sync::Arc};

fn place(path: &str) -> Place {
    Place {
        path: PathBuf::from(path),
        name: path.to_owned().into(),
    }
}

fn path(names: &[&str]) -> ItemPath {
    names
        .iter()
        .fold(ItemPath::root(), |path, name| path.child(name.as_bytes()))
}

/// Árvore com a pasta `a`, que contém o arquivo `b`.
fn tree() -> Arc<hectare_core::Tree> {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let dir = builder.dir_ids().next().unwrap();
    let mut root = Batch::new(builder.root_dir());
    root.push(b"a", Item::dir(dir)).unwrap();
    builder.add(&root).unwrap();
    let mut inside = Batch::new(dir);
    let size = ByteSize::new(1);
    inside.push(b"b", Item::file(size, size)).unwrap();
    builder.add(&inside).unwrap();
    Arc::new(builder.finish().unwrap())
}

fn session(cx: &mut TestAppContext) -> Entity<Session> {
    cx.update(|cx| cx.new(|_| Session::default()))
}

#[gpui_kit::test]
fn discards_results_of_an_older_reading(cx: &mut TestAppContext) {
    session(cx).update(cx, |session, cx| {
        let old = session.start(place("/um"), cx);
        let new = session.start(place("/dois"), cx);
        session.show_tree(old, tree(), cx);
        assert!(matches!(session.content(), Content::Live(_)));
        session.show_tree(new, tree(), cx);
        assert!(matches!(session.content(), Content::Ready(_)));
        // Um aviso que ficou no caminho não apaga o resultado da seguinte.
        session.show_preview(old, Arc::new(Preview::default()), cx);
        assert!(matches!(session.content(), Content::Ready(_)));
        session.close(cx);
        session.show_tree(new, tree(), cx);
        assert!(matches!(session.content(), Content::Empty));
    });
}

#[gpui_kit::test]
fn reading_again_keeps_the_place_on_screen(cx: &mut TestAppContext) {
    session(cx).update(cx, |session, cx| {
        session.start(place("/um"), cx);
        session.enter(path(&["a"]), cx);
        session.select(Some(path(&["a", "b"])), cx);
        let again = session.start(place("/um"), cx);
        assert_eq!(session.folder(), &path(&["a"]));
        session.show_tree(again, tree(), cx);
        assert_eq!(session.folder(), &path(&["a"]));
        assert_eq!(session.selected(), Some(&path(&["a", "b"])));

        let again = session.start(place("/um"), cx);
        assert!(matches!(session.content(), Content::Ready(_)));
        session.show_preview(again, Arc::new(Preview::default()), cx);
        assert!(matches!(session.content(), Content::Live(_)));

        session.show_tree(again, tree(), cx);
        session.start(place("/dois"), cx);
        assert!(matches!(session.content(), Content::Live(_)));
        assert_eq!(session.folder(), &ItemPath::root());
        assert_eq!(session.selected(), None);
    });
}

#[gpui_kit::test]
fn a_folder_that_vanished_goes_back_to_the_nearest_one(cx: &mut TestAppContext) {
    session(cx).update(cx, |session, cx| {
        let reading = session.start(place("/um"), cx);
        session.enter(path(&["a", "sumiu", "x"]), cx);
        session.show_tree(reading, tree(), cx);
        assert_eq!(session.folder(), &path(&["a"]));
    });
}

#[gpui_kit::test]
fn going_up_selects_where_it_came_from(cx: &mut TestAppContext) {
    session(cx).update(cx, |session, cx| {
        session.enter(path(&["a", "b", "c"]), cx);
        session.enter(ItemPath::root(), cx);
        assert_eq!(session.selected(), Some(&path(&["a"])));
        assert!(!session.go_up(cx));
        session.enter(path(&["a"]), cx);
        assert_eq!(session.selected(), None);
        assert!(session.go_up(cx));
        assert_eq!(session.selected(), Some(&path(&["a"])));
    });
}

#[gpui_kit::test]
fn selecting_opens_the_folders_above(cx: &mut TestAppContext) {
    session(cx).update(cx, |session, cx| {
        session.select(Some(path(&["a", "b", "c"])), cx);
        let expected = [ItemPath::root(), path(&["a"]), path(&["a", "b"])];
        assert_eq!(session.visible_folders(), expected);
        // Uma pasta aberta dentro de uma fechada não aparece.
        session.set_open(path(&["a"]), false, cx);
        assert_eq!(session.visible_folders(), [ItemPath::root()]);
        assert_eq!(session.selected(), Some(&path(&["a"])));
        session.set_open(path(&["a"]), true, cx);
        assert_eq!(session.visible_folders(), expected);
    });
}

#[gpui_kit::test]
fn choosing_a_column_twice_reverses_it(cx: &mut TestAppContext) {
    session(cx).update(cx, |session, cx| {
        let sort = |key, direction| Sort { key, direction };
        assert_eq!(session.sort(), sort(SortKey::Disk, Direction::Descending));
        session.sort_by(SortKey::Name, cx);
        assert_eq!(session.sort(), sort(SortKey::Name, Direction::Ascending));
        session.sort_by(SortKey::Name, cx);
        assert_eq!(session.sort(), sort(SortKey::Name, Direction::Descending));
    });
}

#[gpui_kit::test]
fn full_path_starts_at_the_place(cx: &mut TestAppContext) {
    session(cx).update(cx, |session, cx| {
        assert_eq!(session.full_path(&ItemPath::root()), None);
        let root = if cfg!(windows) { "C:\\" } else { "/" };
        session.start(place(root), cx);
        let separator = std::path::MAIN_SEPARATOR;
        let expected = format!("{root}a{separator}b");
        assert_eq!(session.full_path(&path(&["a", "b"])), Some(expected));
    });
}

#[gpui_kit::test]
fn only_a_whole_reading_can_be_cleaned(cx: &mut TestAppContext) {
    session(cx).update(cx, |session, cx| {
        let reading = session.start(place("/um"), cx);
        session.show_preview(reading, Arc::new(Preview::default()), cx);
        assert!(!session.can_clean());
        session.show_tree(reading, tree(), cx);
        assert!(session.can_clean());
        // Enquanto lê de novo, o resultado antigo fica na tela, mas já não vale.
        let again = session.start(place("/um"), cx);
        assert!(!session.can_clean());
        session.show_cancelled(again, tree(), cx);
        assert!(!session.can_clean());
    });
}

#[gpui_kit::test]
fn nothing_can_be_cleaned_or_saved_from_an_old_reading(cx: &mut TestAppContext) {
    let day = Timestamp::from_unix(1_796_148_240).unwrap();
    session(cx).update(cx, |session, cx| {
        let reading = session.start(place("/um"), cx);
        assert!(session.current_tree().is_none());
        session.show_tree(reading, tree(), cx);
        assert!(session.current_tree().is_some());
        session.enter(path(&["a"]), cx);
        session.add_to_cleanup([path(&["a", "b"])], cx);

        // O mesmo lugar em outra data continua na mesma pasta, mas o que ia ser
        // apagado não vale para ela.
        session.show_saved(place("/um"), tree(), day, None, cx);
        assert_eq!(session.taken(), Some(day));
        assert_eq!(session.folder(), &path(&["a"]));
        assert!(session.cleanup().is_empty());
        assert!(!session.can_clean() && session.current_tree().is_none());
        session.add_to_cleanup([path(&["a", "b"])], cx);
        assert!(session.cleanup().is_empty());
        // A leitura que estava em andamento chegou tarde.
        session.show_tree(reading, tree(), cx);
        assert_eq!(session.taken(), Some(day));

        // Ao ler agora, os números antigos saem da tela na hora.
        let again = session.start(place("/um"), cx);
        assert_eq!(session.taken(), None);
        assert!(matches!(session.content(), Content::Live(_)));
        session.show_tree(again, tree(), cx);
        assert!(session.can_clean() && session.current_tree().is_some());

        session.show_saved(place("/dois"), tree(), day, None, cx);
        assert_eq!(session.folder(), &ItemPath::root());
        session.close(cx);
        assert_eq!(session.taken(), None);
    });
}

#[gpui_kit::test]
fn the_cleanup_list_follows_the_tree(cx: &mut TestAppContext) {
    session(cx).update(cx, |session, cx| {
        let reading = session.start(place("/um"), cx);
        session.show_tree(reading, tree(), cx);
        session.add_to_cleanup([path(&["a", "b"]), path(&["sumiu"])], cx);
        let again = session.start(place("/um"), cx);
        assert_eq!(session.cleanup().len(), 2);
        session.show_tree(again, tree(), cx);
        assert_eq!(session.cleanup().len(), 1);
        session.start(place("/dois"), cx);
        assert!(session.cleanup().is_empty());
    });
}

#[gpui_kit::test]
fn what_was_deleted_leaves_the_screen(cx: &mut TestAppContext) {
    session(cx).update(cx, |session, cx| {
        let reading = session.start(place("/um"), cx);
        let old = tree();
        session.show_tree(reading, old.clone(), cx);
        session.enter(path(&["a"]), cx);
        session.select(Some(path(&["a", "b"])), cx);
        session.add_to_cleanup([path(&["a"])], cx);
        let new = Arc::new(old.without(&[path(&["a"])]).unwrap());

        assert!(!session.update_tree(&tree(), new.clone(), cx));
        assert_eq!(session.cleanup().len(), 1, "outra árvore está na tela");
        assert!(session.update_tree(&old, new, cx));
        assert!(session.cleanup().is_empty() && session.selected().is_none());
        assert_eq!(session.folder(), &ItemPath::root());
        assert!(session.can_clean());
    });
}
