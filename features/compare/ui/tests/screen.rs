//! A aba Comparar numa janela de teste, com mouse, teclado e arquivos de verdade.

#![expect(
    clippy::unwrap_used,
    reason = "em um teste, um erro inesperado deve parar tudo"
)]

use gpui_kit::{
    AppContext as _, ClipboardItem, Context, ElementId, Entity, IntoElement, ParentElement as _,
    Render, Styled as _, TestAppContext, VisualTestContext, Window, component::v_flex, div, px,
    size, test::TestWindowExt as _,
};
use hectare_core::{Batch, ByteSize, Item, ItemPath, Timestamp, Tree, TreeBuilder};
use hectare_design::{Design, Language, Look};
use hectare_session::{Content, Place, Session};
use hectare_snapshot::{Details, Library, VolumeInfo};
use hectare_snapshot_ui::{Comparer, Links, Shelf, bind_keys, view_controls};
use hectare_testkit::nested::{self, Nested, dir, file};
use jiff::tz::TimeZone;
use std::{fs, path::Path, rc::Rc, sync::Arc};
use tempfile::TempDir;

const DAY: i64 = 86_400;
const NOW: i64 = 1_790_000_000;
const MB: u64 = 1 << 20;
/// Número do disco que o teste informa como o de agora.
const DISK: u64 = 7;

struct Screen {
    session: Entity<Session>,
    comparer: Entity<Comparer>,
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let footer = self.comparer.update(cx, |comparer, cx| comparer.footer(cx));
        v_flex()
            .size_full()
            .children(view_controls(&self.comparer, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.comparer.clone()),
            )
            .child(footer)
    }
}

/// O que havia: um vídeo que cresceu, um que sumiu e um que não mudou.
fn old() -> Vec<Nested> {
    vec![
        dir(
            "Vídeos",
            vec![file("Praia.mp4", 10 * MB), file("Velho.mkv", 40 * MB)],
        ),
        dir("Fotos", vec![file("Sol.png", 5 * MB)]),
    ]
}

fn new() -> Vec<Nested> {
    vec![
        dir(
            "Vídeos",
            vec![file("Praia.mp4", 30 * MB), file("Novo.mp4", 90 * MB)],
        ),
        dir("Fotos", vec![file("Sol.png", 5 * MB)]),
    ]
}

fn details(days_ago: i64, disk: u64) -> Details {
    Details {
        taken: Timestamp::from_unix(NOW - days_ago * DAY).unwrap(),
        volume: VolumeInfo {
            id: Some(disk),
            space: None,
        },
    }
}

fn library(folder: &TempDir) -> Library {
    Library::new(folder.path().join("leituras"))
}

fn save(folder: &TempDir, tree: &Tree, days_ago: i64, disk: u64) -> std::path::PathBuf {
    let saved = library(folder).add(tree, details(days_ago, disk), &TimeZone::UTC);
    saved.unwrap().path
}

fn open<'a>(
    folder: &TempDir,
    tree: Tree,
    cx: &'a mut TestAppContext,
) -> (Entity<Screen>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        bind_keys(cx);
        let look = Look {
            language: Language::Portuguese,
            ..Look::default()
        };
        Design::apply(look, hectare_design::Library::load(None), cx);
    });
    let library = library(folder);
    let (screen, cx) = cx.add_window_view(|window, cx| {
        let session = cx.new(|_| Session::default());
        let links = Links {
            library: Some(library),
            volume: |_| Some(DISK),
            name: |path| path.display().to_string().into(),
            date: Rc::new(|_| Timestamp::from_unix(NOW).unwrap()),
        };
        let shelf = cx.new(|cx| Shelf::new(links, cx));
        let comparer = cx.new(|cx| Comparer::new(session.clone(), shelf, window, cx));
        cx.observe(&comparer, |_, _, cx| cx.notify()).detach();
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        Screen { session, comparer }
    });
    cx.executor().allow_parking();
    cx.simulate_resize(size(px(1024.), px(640.)));
    let session = screen.read_with(cx, |screen, _| screen.session.clone());
    session.update(cx, |session, cx| {
        let place = Place {
            path: "/dados".into(),
            name: "Dados".into(),
        };
        let reading = session.start(place, cx);
        session.show_tree(reading, Arc::new(tree), cx);
    });
    cx.update(|window, cx| {
        let comparer = screen.read(cx).comparer.clone();
        comparer.update(cx, |comparer, cx| comparer.set_shown(true, cx));
        window.focus(
            &gpui_kit::Focusable::focus_handle(comparer.read(cx), cx),
            cx,
        );
    });
    settle(cx);
    (screen, cx)
}

/// Espera as contas e os arquivos, que ficam em segundo plano, e desenha de novo.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..4 {
        cx.run_until_parked();
        cx.update(|window, cx| window.render_frame(cx));
    }
}

fn click(id: impl Into<ElementId>, cx: &mut VisualTestContext) {
    let id = id.into();
    cx.update(|window, cx| window.click(id, cx));
    settle(cx);
}

fn press(keys: &[&str], cx: &mut VisualTestContext) {
    for key in keys {
        cx.update(|window, cx| window.press(key, cx));
        settle(cx);
    }
}

fn exists(id: impl Into<ElementId>, cx: &mut VisualTestContext) -> bool {
    let id = id.into();
    cx.update(|window, _| window.try_find(id).is_some())
}

fn rows(cx: &mut VisualTestContext) -> usize {
    (0..20_usize)
        .take_while(|row| exists(("row", *row), cx))
        .count()
}

fn label(id: &'static str, cx: &mut VisualTestContext) -> String {
    cx.update(|window, _| window.find(id).label().unwrap().to_owned())
}

fn choose(menu: &'static str, position: usize, cx: &mut VisualTestContext) {
    click(menu, cx);
    press(&vec!["down"; position], cx);
    press(&["enter"], cx);
}

fn tree(items: &[Nested]) -> Tree {
    nested::tree(items).unwrap()
}

#[gpui_kit::test]
fn the_chips_choose_what_the_file_list_shows(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    save(&folder, &tree(&old()), 25, DISK);
    let (_screen, cx) = open(&folder, tree(&new()), cx);
    assert_eq!(rows(cx), 2, "as duas pastas, mesmo a que não mudou");
    assert!(!exists("kind-new", cx));
    click("view-files", cx);
    // Novo.mp4, Velho.mkv e Praia.mp4, da maior diferença para a menor.
    assert_eq!(rows(cx), 3);
    press(&["down"], cx);
    assert_eq!(label("footer-title", cx), "Novo.mp4");
    // A seleção continua no mesmo arquivo quando as outras linhas saem.
    click("kind-gone", cx);
    assert_eq!(rows(cx), 2);
    assert_eq!(label("footer-title", cx), "Novo.mp4");
    click("kind-new", cx);
    assert_eq!(rows(cx), 1);
    click("kind-grew", cx);
    assert_eq!(rows(cx), 0);
    click("kind-gone", cx);
    press(&["down"], cx);
    assert_eq!(label("footer-title", cx), "Velho.mkv");
}

#[gpui_kit::test]
fn the_menus_change_the_dates(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    save(&folder, &tree(&[file("a", 1)]), 60, DISK);
    save(&folder, &tree(&old()), 25, DISK);
    let (_screen, cx) = open(&folder, tree(&new()), cx);
    let recent = label("side-before", cx);
    // Há um item por leitura, da mais nova para a mais antiga.
    choose("side-before", 2, cx);
    let oldest = label("side-before", cx);
    assert_ne!(recent, oldest);
    assert_eq!(rows(cx), 3, "sumiu `a`, e as duas pastas são novas");
    // Na data nova, o primeiro é "Agora".
    choose("side-after", 2, cx);
    assert_ne!(label("side-after", cx), "Depois: agora");
    click("view-files", cx);
    assert_eq!(rows(cx), 4);
}

#[gpui_kit::test]
fn a_change_on_disk_keeps_the_place_and_the_selection(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    save(&folder, &tree(&old()), 25, DISK);
    let (screen, cx) = open(&folder, tree(&new()), cx);
    click("view-files", cx);
    press(&["down", "down"], cx);
    let selected = label("footer-title", cx);
    let session = screen.read_with(cx, |screen, _| screen.session.clone());
    let current = session.read_with(cx, |session, _| match session.content() {
        Content::Ready(tree) => tree.clone(),
        _ => panic!("a leitura terminou"),
    });
    let mut items = new();
    items.push(file("chegou.bin", 200 * MB));
    session.update(cx, |session, cx| {
        assert!(session.update_tree(&current, Arc::new(tree(&items)), cx));
    });
    settle(cx);
    assert_eq!(rows(cx), 4);
    assert_eq!(label("footer-title", cx), selected);
    // A árvore que saiu da tela não fica presa na comparação.
    assert_eq!(Arc::strong_count(&current), 1);
}

#[gpui_kit::test]
fn out_of_sight_it_holds_nothing_new(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    save(&folder, &tree(&old()), 25, DISK);
    let (screen, cx) = open(&folder, tree(&new()), cx);
    click("view-treemap", cx);
    let (session, comparer) = screen.read_with(cx, |screen, _| {
        (screen.session.clone(), screen.comparer.clone())
    });
    let current = session.read_with(cx, |session, _| match session.content() {
        Content::Ready(tree) => tree.clone(),
        _ => panic!("a leitura terminou"),
    });
    comparer.update(cx, |comparer, cx| comparer.set_shown(false, cx));
    session.update(cx, Session::close);
    settle(cx);
    assert_eq!(Arc::strong_count(&current), 1);
}

#[gpui_kit::test]
fn a_folder_that_was_not_read_is_not_compared(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let ids = builder.dir_ids();
    let (closed, open_dir) = (ids.next().unwrap(), ids.next().unwrap());
    let mut root = Batch::new(builder.root_dir());
    root.push("Vídeos".as_bytes(), Item::dir(closed)).unwrap();
    root.push(b"Fotos", Item::dir(open_dir)).unwrap();
    let mut videos = Batch::new(closed);
    videos.mark_incomplete();
    let mut photos = Batch::new(open_dir);
    let size = ByteSize::new(MB);
    photos.push(b"Sol.png", Item::file(size, size)).unwrap();
    for batch in [&root, &videos, &photos] {
        builder.add(batch).unwrap();
    }
    save(&folder, &builder.finish().unwrap(), 25, DISK);
    let (_screen, cx) = open(&folder, tree(&new()), cx);
    assert!(exists("doubt-unread", cx));
    assert!(!exists("doubt-disk", cx));
    // Os vídeos não aparecem como novos: não dá para saber.
    click("view-files", cx);
    assert_eq!(rows(cx), 1);
}

#[gpui_kit::test]
fn another_disk_with_the_same_letter_warns(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    save(&folder, &tree(&old()), 25, DISK + 1);
    let (_screen, cx) = open(&folder, tree(&new()), cx);
    assert!(exists("doubt-disk", cx));
    assert_eq!(rows(cx), 2);
}

#[gpui_kit::test]
fn opens_a_reading_from_another_folder(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let (_screen, cx) = open(&folder, tree(&new()), cx);
    let other = tempfile::tempdir().unwrap();
    let path = save(&other, &tree(&old()), 25, DISK);
    click("open-reading-file", cx);
    let chosen = path.clone();
    cx.simulate_path_prompt_response(move |_| Some(vec![chosen]));
    settle(cx);
    assert!(exists("side-before", cx));
    assert_eq!(rows(cx), 2);

    // De outro lugar, não há o que comparar, e a tela diz por quê.
    let elsewhere = nested::tree_at(b"/outro", &old()).unwrap();
    let wrong = save(&other, &elsewhere, 3, DISK);
    choose("side-before", 2, cx);
    cx.simulate_path_prompt_response(move |_| Some(vec![wrong]));
    settle(cx);
    assert!(exists("close-shelf", cx));
    assert_eq!(rows(cx), 2);
}

#[gpui_kit::test]
fn saving_keeps_the_dates_on_the_screen(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    save(&folder, &tree(&old()), 25, DISK);
    let (_screen, cx) = open(&folder, tree(&new()), cx);
    click("view-files", cx);
    let (before, count) = (label("side-before", cx), rows(cx));
    click("save-reading", cx);
    assert_eq!(library(&folder).list().unwrap().len(), 2);
    assert_eq!(label("side-before", cx), before);
    assert_eq!(rows(cx), count);
}

#[gpui_kit::test]
fn failing_to_save_says_so_and_leaves_no_file(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    // No lugar da pasta das leituras há um arquivo.
    fs::write(folder.path().join("leituras"), b"x").unwrap();
    let (_screen, cx) = open(&folder, tree(&new()), cx);
    click("save-first", cx);
    assert!(exists("close-shelf", cx));
    assert!(!exists("side-before", cx));
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[gpui_kit::test]
fn exports_the_list_on_the_screen(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    save(&folder, &tree(&old()), 25, DISK);
    let (_screen, cx) = open(&folder, tree(&new()), cx);
    click("view-files", cx);
    click("kind-gone", cx);
    choose("export", 1, cx);
    cx.simulate_new_path_selection(|_| Some(folder.path().join("mudanças")));
    settle(cx);
    let text = fs::read_to_string(folder.path().join("mudanças.csv")).unwrap();
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 3, "o título e os dois arquivos da tela");
    assert!(lines[1].starts_with("Novo.mp4;"));
}

#[gpui_kit::test]
fn copies_the_path_and_goes_up_with_the_keyboard(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    save(&folder, &tree(&old()), 25, DISK);
    let (screen, cx) = open(&folder, tree(&new()), cx);
    cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string(String::new())));
    press(&["down", "ctrl-c"], cx);
    let copied = cx.update(|_, cx| cx.read_from_clipboard().unwrap().text().unwrap());
    let expected = Path::new("/dados").join("Vídeos");
    assert_eq!(copied, expected.display().to_string());
    let folder = |cx: &VisualTestContext| {
        screen.read_with(cx, |screen, cx| screen.session.read(cx).folder().clone())
    };
    press(&["enter"], cx);
    assert_eq!(folder(cx), ItemPath::root().child("Vídeos".as_bytes()));
    press(&["backspace"], cx);
    assert_eq!(folder(cx), ItemPath::root());
    // A pasta de onde se veio fica selecionada.
    assert_eq!(label("footer-title", cx), "Vídeos");
}
