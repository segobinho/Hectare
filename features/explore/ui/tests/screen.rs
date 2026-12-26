//! A tabela numa janela de teste, com mouse e teclado.

#![expect(
    clippy::unwrap_used,
    reason = "em um teste, um erro inesperado deve parar tudo"
)]

use gpui_kit::{
    AppContext as _, Context, Entity, Focusable as _, IntoElement, ParentElement as _, Render,
    Styled as _, TestAppContext, VisualTestContext, Window, component::v_flex, div,
    test::TestWindowExt as _,
};
use hectare_core::{Direction, ItemPath, SortKey};
use hectare_design::{Design, Language, Library, Look, Mode, Zoom};
use hectare_explore_ui::{FileTable, bind_keys, breadcrumb, selection_bar};
use hectare_session::{Place, Session};
use hectare_testkit::nested::{dir, file, tree};
use std::sync::Arc;

struct Screen {
    session: Entity<Session>,
    table: Entity<FileTable>,
    went_home: bool,
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let this = cx.entity();
        v_flex()
            .size_full()
            .child(breadcrumb(
                &self.session,
                move |_, cx| this.update(cx, |this, _| this.went_home = true),
                cx,
            ))
            .child(div().flex_1().min_h_0().child(self.table.clone()))
            .child(selection_bar(&self.session, None, cx))
    }
}

fn path(names: &[&str]) -> ItemPath {
    names
        .iter()
        .fold(ItemPath::root(), |path, name| path.child(name.as_bytes()))
}

/// Linhas: `fotos` (com `mar` e `sol`), `texto`, `vazia`.
fn open(cx: &mut TestAppContext) -> (Entity<Screen>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        bind_keys(cx);
        let look = Look {
            theme: "aerial".into(),
            mode: Mode::Dark,
            zoom: Zoom::Normal,
            language: Language::Portuguese,
        };
        Design::apply(look, Library::load(None), cx);
    });
    let items = [
        dir("fotos", vec![file("mar", 40_000), file("sol", 20_000)]),
        file("texto", 30_000),
        dir("vazia", vec![]),
    ];
    let tree = Arc::new(tree(&items).unwrap());
    let (screen, cx) = cx.add_window_view(|window, cx| {
        let session = cx.new(|_| Session::default());
        session.update(cx, |session, cx| {
            let place = Place {
                path: "/dados".into(),
                name: "Dados".into(),
            };
            let reading = session.start(place, cx);
            session.show_tree(reading, tree, cx);
        });
        let table = cx.new(|cx| FileTable::new(session.clone(), window, cx));
        window.focus(&table.focus_handle(cx), cx);
        Screen {
            session,
            table,
            went_home: false,
        }
    });
    settle(cx);
    (screen, cx)
}

/// Espera as linhas, que são montadas em segundo plano, e desenha de novo.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update(|window, cx| window.render_frame(cx));
    }
}

fn press(keys: &[&str], cx: &mut VisualTestContext) {
    for key in keys {
        cx.update(|window, cx| window.press(key, cx));
        settle(cx);
    }
}

fn selected(screen: &Entity<Screen>, cx: &mut VisualTestContext) -> Option<ItemPath> {
    cx.update(|_, cx| screen.read(cx).session.read(cx).selected().cloned())
}

fn folder(screen: &Entity<Screen>, cx: &mut VisualTestContext) -> ItemPath {
    cx.update(|_, cx| screen.read(cx).session.read(cx).folder().clone())
}

fn is_open(screen: &Entity<Screen>, folder: &[&str], cx: &mut VisualTestContext) -> bool {
    cx.update(|_, cx| {
        let session = screen.read(cx).session.read(cx);
        session.open_folders().contains(&path(folder))
    })
}

#[gpui_kit::test]
fn the_keyboard_reaches_everything(cx: &mut TestAppContext) {
    let (screen, cx) = open(cx);
    press(&["down"], cx);
    assert_eq!(selected(&screen, cx), Some(path(&["fotos"])));
    // Direita abre e depois entra na lista. Esquerda faz o caminho de volta.
    press(&["right"], cx);
    assert!(is_open(&screen, &["fotos"], cx));
    assert_eq!(selected(&screen, cx), Some(path(&["fotos"])));
    press(&["right", "down"], cx);
    assert_eq!(selected(&screen, cx), Some(path(&["fotos", "sol"])));
    press(&["left"], cx);
    assert_eq!(selected(&screen, cx), Some(path(&["fotos"])));
    press(&["left"], cx);
    assert!(!is_open(&screen, &["fotos"], cx));
    press(&["enter"], cx);
    assert_eq!(folder(&screen, cx), path(&["fotos"]));
    press(&["backspace"], cx);
    assert_eq!(folder(&screen, cx), path(&[]));
    assert_eq!(selected(&screen, cx), Some(path(&["fotos"])));
    press(&["escape"], cx);
    assert_eq!(selected(&screen, cx), None);
}

#[gpui_kit::test]
fn an_empty_open_folder_does_not_move_the_selection(cx: &mut TestAppContext) {
    let (screen, cx) = open(cx);
    press(&["end", "right", "right"], cx);
    assert_eq!(selected(&screen, cx), Some(path(&["vazia"])));
    // Enter num arquivo não faz nada.
    press(&["up", "enter"], cx);
    assert_eq!(selected(&screen, cx), Some(path(&["texto"])));
    assert_eq!(folder(&screen, cx), path(&[]));
}

#[gpui_kit::test]
fn the_mouse_opens_selects_and_enters(cx: &mut TestAppContext) {
    let (screen, cx) = open(cx);
    cx.update(|window, cx| window.click(("arrow", 0usize), cx));
    settle(cx);
    assert!(is_open(&screen, &["fotos"], cx));
    assert_eq!(selected(&screen, cx), None);
    cx.update(|window, cx| window.click(("row", 1usize), cx));
    settle(cx);
    assert_eq!(selected(&screen, cx), Some(path(&["fotos", "mar"])));
    cx.update(|window, cx| window.click(("arrow", 0usize), cx));
    settle(cx);
    cx.update(|window, cx| window.double_click(("row", 0usize), cx));
    settle(cx);
    assert_eq!(folder(&screen, cx), path(&["fotos"]));
    cx.update(|window, cx| window.click("step-0", cx));
    settle(cx);
    assert_eq!(folder(&screen, cx), path(&[]));
    cx.update(|window, cx| window.click("enter-folder", cx));
    settle(cx);
    assert_eq!(folder(&screen, cx), path(&["fotos"]));
    cx.update(|window, cx| window.click("home", cx));
    assert!(cx.update(|_, cx| screen.read(cx).went_home));
}

#[gpui_kit::test]
fn a_column_title_changes_the_order_and_keeps_the_selection(cx: &mut TestAppContext) {
    let (screen, cx) = open(cx);
    cx.update(|window, cx| window.click(("row", 1usize), cx));
    settle(cx);
    cx.update(|window, cx| window.click("sort-Name", cx));
    settle(cx);
    cx.update(|window, cx| window.click("sort-Name", cx));
    settle(cx);
    let sort = cx.update(|_, cx| screen.read(cx).session.read(cx).sort());
    assert_eq!(
        (sort.key, sort.direction),
        (SortKey::Name, Direction::Descending)
    );
    assert_eq!(selected(&screen, cx), Some(path(&["texto"])));
    // A seleção seguiu o item: agora `vazia` vem antes dele.
    press(&["up"], cx);
    assert_eq!(selected(&screen, cx), Some(path(&["vazia"])));
}

#[gpui_kit::test]
fn copies_the_full_path(cx: &mut TestAppContext) {
    let (_, cx) = open(cx);
    press(&["down", "down"], cx);
    cx.update(|window, cx| {
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-c"
            } else {
                "ctrl-c"
            },
            cx,
        );
    });
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    let expected = std::path::Path::new("/dados").join("texto");
    assert_eq!(copied.as_deref(), expected.to_str());
}
