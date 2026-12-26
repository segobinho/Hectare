//! A tabela e o gráfico numa janela de teste, com mouse e teclado.

#![expect(
    clippy::unwrap_used,
    reason = "em um teste, um erro inesperado deve parar tudo"
)]

use gpui_kit::{
    AppContext as _, Context, Entity, Focusable as _, IntoElement, ParentElement as _, Render,
    Styled as _, TestAppContext, VisualTestContext, Window,
    component::v_flex,
    div, point, px,
    test::{ClickOptions, TestWindowExt as _},
};
use hectare_core::{Direction, ItemPath, SortKey};
use hectare_design::{Design, Language, Library, Look, Mode, Zoom};
use hectare_explore_ui::{ExplorePreferences, Explorer, bind_keys, breadcrumb, selection_bar};
use hectare_session::{Place, Session};
use hectare_testkit::nested::{dir, file, tree};
use std::sync::Arc;

struct Screen {
    session: Entity<Session>,
    explorer: Entity<Explorer>,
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
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.explorer.clone()),
            )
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
            animations: None,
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
        let preferences = ExplorePreferences::default();
        let explorer = cx.new(|cx| Explorer::new(session.clone(), preferences, window, cx));
        window.focus(&explorer.focus_handle(cx), cx);
        Screen {
            session,
            explorer,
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

/// Clica no gráfico, em um ponto dado em partes de um da largura e da altura.
fn click_chart(x: f32, y: f32, count: usize, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let size = window.find("chart").bounds().size;
        let offset = point(size.width * x, size.height * y);
        let options = ClickOptions::new().with_offset(offset).with_count(count);
        window.click_with_options("chart", options, cx);
    });
    settle(cx);
}

#[gpui_kit::test]
fn a_click_in_the_chart_selects_in_the_table(cx: &mut TestAppContext) {
    let (screen, cx) = open(cx);
    // `fotos` fica à esquerda, com `mar` no alto ou à esquerda.
    click_chart(0.1, 0.3, 1, cx);
    let photo = selected(&screen, cx).unwrap();
    assert_eq!(photo, path(&["fotos", "mar"]));
    // A tabela abriu a pasta para mostrar o item.
    assert!(is_open(&screen, &["fotos"], cx));
    cx.update(|window, cx| window.click(("row", 1usize), cx));
    settle(cx);
    assert_eq!(selected(&screen, cx), Some(photo));
    click_chart(0.95, 0.5, 1, cx);
    assert_eq!(selected(&screen, cx), Some(path(&["texto"])));
}

#[gpui_kit::test]
fn a_double_click_in_the_chart_enters_the_folder(cx: &mut TestAppContext) {
    let (screen, cx) = open(cx);
    // Em um arquivo, só seleciona.
    click_chart(0.95, 0.5, 2, cx);
    assert_eq!(folder(&screen, cx), path(&[]));
    // Na faixa com o nome da pasta.
    cx.update(|window, cx| {
        let options = ClickOptions::new()
            .with_offset(point(px(20.), px(8.)))
            .with_count(2);
        window.click_with_options("chart", options, cx);
    });
    settle(cx);
    assert_eq!(folder(&screen, cx), path(&["fotos"]));
}

#[gpui_kit::test]
fn the_keyboard_walks_through_the_chart(cx: &mut TestAppContext) {
    let (screen, cx) = open(cx);
    // O clique traz o teclado para o gráfico.
    click_chart(0.95, 0.5, 1, cx);
    press(&["escape"], cx);
    assert_eq!(selected(&screen, cx), None);
    press(&["right"], cx);
    assert_eq!(selected(&screen, cx), Some(path(&["fotos"])));
    press(&["right"], cx);
    assert_eq!(selected(&screen, cx), Some(path(&["texto"])));
    // Depois do último não há outro.
    press(&["right"], cx);
    assert_eq!(selected(&screen, cx), Some(path(&["texto"])));
    press(&["left", "down"], cx);
    assert_eq!(selected(&screen, cx), Some(path(&["fotos", "mar"])));
    press(&["right"], cx);
    assert_eq!(selected(&screen, cx), Some(path(&["fotos", "sol"])));
    press(&["up"], cx);
    assert_eq!(selected(&screen, cx), Some(path(&["fotos"])));
    press(&["up"], cx);
    assert_eq!(selected(&screen, cx), Some(path(&["fotos"])));
    press(&["enter"], cx);
    assert_eq!(folder(&screen, cx), path(&["fotos"]));
    press(&["backspace"], cx);
    assert_eq!(folder(&screen, cx), path(&[]));
    press(&["escape"], cx);
    assert_eq!(selected(&screen, cx), None);
}

#[gpui_kit::test]
fn the_divider_gives_space_to_the_table(cx: &mut TestAppContext) {
    let (screen, cx) = open(cx);
    let width = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let explorer = screen.read(cx).explorer.clone();
            explorer.read(cx).preferences(cx).table_width
        })
    };
    let before = cx.update(|window, _| window.find("chart").bounds());
    let start = cx.update(|window, _| window.find("divider").bounds().center());
    cx.update(|window, cx| window.drag(start, start + point(px(100.), px(0.)), cx));
    settle(cx);
    assert_eq!(width(cx), 472);
    let after = cx.update(|window, _| window.find("chart").bounds());
    assert_eq!(before.size.width - after.size.width, px(100.));
    cx.update(|window, cx| window.double_click("divider", cx));
    settle(cx);
    assert_eq!(width(cx), 372);
}

/// O que um leitor de tela diria do item selecionado no gráfico.
fn spoken(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|window, _| {
        let chart = window.find("chart");
        chart.description().map(ToOwned::to_owned)
    })
}

#[gpui_kit::test]
fn the_selection_survives_a_change_of_chart_and_size(cx: &mut TestAppContext) {
    let (screen, cx) = open(cx);
    cx.update(|window, cx| window.click(("row", 0usize), cx));
    settle(cx);
    let before = spoken(cx).unwrap();
    assert!(before.starts_with("fotos, "), "{before}");
    cx.simulate_resize(gpui_kit::size(px(1400.), px(900.)));
    settle(cx);
    assert_eq!(spoken(cx).as_ref(), Some(&before));
    assert_eq!(selected(&screen, cx), Some(path(&["fotos"])));
    // Uma pasta vazia não tem forma, e o gráfico não marca outra no lugar.
    press(&["end"], cx);
    assert_eq!(selected(&screen, cx), Some(path(&["vazia"])));
    assert_eq!(spoken(cx), None);
}

#[gpui_kit::test]
fn an_empty_folder_has_no_chart_and_does_not_get_in_the_way(cx: &mut TestAppContext) {
    let (screen, cx) = open(cx);
    press(&["end", "enter"], cx);
    assert_eq!(folder(&screen, cx), path(&["vazia"]));
    click_chart(0.5, 0.5, 2, cx);
    press(&["right", "down", "up", "enter"], cx);
    assert_eq!(selected(&screen, cx), None);
    press(&["backspace"], cx);
    assert_eq!(folder(&screen, cx), path(&[]));
}

#[gpui_kit::test]
fn the_table_scrolls_to_what_the_chart_selects(cx: &mut TestAppContext) {
    let (screen, cx) = open(cx);
    let files: Vec<_> = (0..300)
        .map(|number| file(&format!("{number:03}"), 1_000 - number))
        .collect();
    let tree = Arc::new(tree(&files).unwrap());
    let session = cx.update(|_, cx| screen.read(cx).session.clone());
    let select = |name: &str, cx: &mut VisualTestContext| {
        session.update(cx, |session, cx| session.select(Some(path(&[name])), cx));
        settle(cx);
    };
    let is_visible = |row: usize, cx: &mut VisualTestContext| {
        cx.update(|window, _| window.try_find(("row", row)).is_some())
    };
    session.update(cx, |session, cx| {
        let place = session.place().unwrap().clone();
        let reading = session.start(place, cx);
        session.show_tree(reading, tree, cx);
    });
    settle(cx);
    assert!(!is_visible(250, cx));
    select("250", cx);
    assert!(is_visible(250, cx));
    // O que já está à vista não sai do lugar.
    select("252", cx);
    assert!(is_visible(250, cx));
}
