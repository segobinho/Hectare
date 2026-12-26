use super::{Main, Page, bind_keys};
use crate::preferences::Store;
use gpui_kit::{
    AppContext as _, Entity, TestAppContext, VisualTestContext, component::Root,
    test::TestWindowExt as _,
};
use hectare_design::{Design, Language, Library, Mode};
use hectare_explore_ui::{ChartKind, Coloring};
use std::{fs, path::Path};
use tempfile::TempDir;

/// Pasta de preferências e uma pasta para ler, com `fotos/mar` e `texto`.
struct Folders {
    config: TempDir,
    data: TempDir,
}

fn folders() -> Folders {
    let folders = Folders {
        config: tempfile::tempdir().unwrap(),
        data: tempfile::tempdir().unwrap(),
    };
    let data = folders.data.path();
    fs::create_dir(data.join("fotos")).unwrap();
    fs::write(data.join("fotos/mar"), [0; 90_000]).unwrap();
    fs::write(data.join("texto"), [0; 5000]).unwrap();
    let preferences = serde_json::json!({
        "look": { "language": "pt-BR" },
        "reading": { "recent": [{ "path": data, "disk": 1, "read_at": 0 }] },
    });
    fs::write(saved(&folders), preferences.to_string()).unwrap();
    folders
}

fn saved(folders: &Folders) -> std::path::PathBuf {
    folders.config.path().join("preferences.json")
}

fn open<'a>(
    config: &Path,
    cx: &'a mut TestAppContext,
) -> (Entity<Main>, &'a mut VisualTestContext) {
    let store = Store::open(Some(config.to_owned()));
    cx.update(|cx| {
        gpui_kit::init(cx);
        bind_keys(cx);
        let look = store.preferences().look.clone();
        Design::apply(look, Library::load(None), cx);
    });
    // `Root` é quem leva o Tab de um botão para outro.
    let (root, cx) = cx.add_window_view(|window, cx| {
        let main = cx.new(|cx| Main::new(store, window, cx));
        Root::new(main, window, cx)
    });
    let main = root.read_with(cx, |root, _| root.view().clone().downcast().unwrap());
    settle(cx);
    (main, cx)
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

fn page(main: &Entity<Main>, cx: &VisualTestContext) -> Page {
    main.read_with(cx, |main, _| main.page)
}

fn exists(id: &'static str, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, _| window.try_find(id).is_some())
}

#[gpui_kit::test]
fn reads_a_recent_place_and_walks_through_the_pages(cx: &mut TestAppContext) {
    let folders = folders();
    let (main, cx) = open(folders.config.path(), cx);
    assert_eq!(page(&main, cx), Page::Home);
    cx.update(|window, cx| window.click(("recent", 0_usize), cx));
    settle(cx);
    assert_eq!(page(&main, cx), Page::Explore);
    assert!(cx.update(|window, _| window.try_find(("row", 1_usize)).is_some()));

    click("tab-issues", cx);
    assert_eq!(page(&main, cx), Page::Issues);
    click("open-settings", cx);
    assert_eq!(page(&main, cx), Page::Settings);
    click("back", cx);
    assert_eq!(page(&main, cx), Page::Issues);

    // A leitura continua aberta ao voltar ao início.
    click("home", cx);
    assert_eq!(page(&main, cx), Page::Home);
    click("back", cx);
    assert_eq!(page(&main, cx), Page::Explore);
}

#[gpui_kit::test]
fn shows_cancel_only_while_reading(cx: &mut TestAppContext) {
    let folders = folders();
    let (main, cx) = open(folders.config.path(), cx);
    let path = folders.data.path().to_owned();
    main.update(cx, |main, cx| {
        main.reader.update(cx, |reader, cx| reader.read(path, cx));
    });
    cx.update(|window, cx| window.render_frame(cx));
    assert!(exists("cancel", cx));
    assert!(!exists("read-again", cx));
    cx.update(|window, cx| window.click("cancel", cx));
    settle(cx);
    assert!(!exists("cancel", cx));
    assert!(exists("read-again", cx));
    click("notice-read-again", cx);
    assert!(!exists("notice-read-again", cx));
}

#[gpui_kit::test]
fn the_keyboard_reaches_everything(cx: &mut TestAppContext) {
    let folders = folders();
    let (main, cx) = open(folders.config.path(), cx);
    // O lugar recente é o último item da tela. Seguir para a frente passaria pelos
    // discos deste computador, e nenhum teste deve chegar perto de lê-los.
    press("shift-tab", cx);
    press("enter", cx);
    assert_eq!(page(&main, cx), Page::Explore);
    // As setas já andam na tabela.
    press("down", cx);
    let selected = main.read_with(cx, |main, cx| main.session.read(cx).selected().is_some());
    assert!(selected);

    press("ctrl-,", cx);
    assert_eq!(page(&main, cx), Page::Settings);
    press("escape", cx);
    assert_eq!(page(&main, cx), Page::Explore);
}

#[gpui_kit::test]
fn choices_are_applied_and_saved(cx: &mut TestAppContext) {
    let folders = folders();
    let (_main, cx) = open(folders.config.path(), cx);
    click("open-settings", cx);
    click("mode-light", cx);
    click("theme-graphite", cx);
    click("section-language", cx);
    click("language-en", cx);
    let look = cx.update(|_, cx| Design::global(cx).look.clone());
    assert_eq!(
        (look.mode, look.language, look.theme.as_str()),
        (Mode::Light, Language::English, "graphite")
    );
    let store = Store::open(Some(folders.config.path().to_owned()));
    assert_eq!(store.preferences().look, look);
    assert_eq!(store.preferences().reading.recent.len(), 1);
}

#[gpui_kit::test]
fn a_place_that_does_not_open_goes_back_home_with_a_notice(cx: &mut TestAppContext) {
    let folders = folders();
    let (main, cx) = open(folders.config.path(), cx);
    fs::remove_dir_all(folders.data.path()).unwrap();
    cx.update(|window, cx| window.click(("recent", 0_usize), cx));
    settle(cx);
    assert_eq!(page(&main, cx), Page::Home);
    assert!(exists("notice-try-again", cx));
}

#[gpui_kit::test]
fn damaged_preferences_are_reported_once(cx: &mut TestAppContext) {
    let folders = folders();
    fs::write(saved(&folders), "{").unwrap();
    let (_main, cx) = open(folders.config.path(), cx);
    assert!(exists("close-damage", cx));
    click("close-damage", cx);
    assert!(!exists("close-damage", cx));
}

#[gpui_kit::test]
fn a_new_theme_file_appears_without_restarting(cx: &mut TestAppContext) {
    let folders = folders();
    let themes = folders.config.path().join("themes");
    let (_main, cx) = open(folders.config.path(), cx);
    let count = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let library = Design::global(cx).library();
            (library.themes.len(), library.failures.len())
        })
    };
    let (built_in, _) = count(cx);
    fs::create_dir(&themes).unwrap();
    let theme = include_str!("../../../../shared/design/assets/themes/graphite.json");
    fs::write(themes.join("meu.json"), theme).unwrap();
    fs::write(themes.join("ruim.json"), "{").unwrap();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    settle(cx);
    assert_eq!(count(cx), (built_in + 1, 1));
}

#[gpui_kit::test]
fn tab_goes_from_the_table_to_the_chart(cx: &mut TestAppContext) {
    let folders = folders();
    let (main, cx) = open(folders.config.path(), cx);
    cx.update(|window, cx| window.click(("recent", 0_usize), cx));
    settle(cx);
    // Os títulos das duas colunas ficam no caminho, porque também são botões.
    for _ in 0..3 {
        press("tab", cx);
    }
    // Na tabela, a seta para a direita só abre pastas.
    press("right", cx);
    press("right", cx);
    let selected = main.read_with(cx, |main, cx| main.session.read(cx).selected().cloned());
    assert_eq!(selected.unwrap().names().next(), Some(&b"texto"[..]));
}

#[gpui_kit::test]
fn chart_choices_are_saved(cx: &mut TestAppContext) {
    let folders = folders();
    let (_main, cx) = open(folders.config.path(), cx);
    assert!(!exists("chart-sunburst", cx), "só há gráfico em Explorar");
    cx.update(|window, cx| window.click(("recent", 0_usize), cx));
    settle(cx);
    click("chart-sunburst", cx);
    click("color-age", cx);
    // A largura é gravada quando o arraste termina.
    cx.update(|window, cx| {
        let start = window.find("divider").bounds().center();
        let end = start + gpui_kit::point(gpui_kit::px(50.), gpui_kit::px(0.));
        window.drag(start, end, cx);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(300));
    settle(cx);
    let store = Store::open(Some(folders.config.path().to_owned()));
    let explore = store.preferences().explore;
    assert_eq!(explore.table_width, 422);
    assert_eq!(
        (explore.chart, explore.coloring),
        (ChartKind::Sunburst, Coloring::Age)
    );
}

#[gpui_kit::test]
fn animations_can_be_turned_off(cx: &mut TestAppContext) {
    let folders = folders();
    let (_main, cx) = open(folders.config.path(), cx);
    assert!(!cx.update(|_, cx| cx.reduce_motion()));
    click("open-settings", cx);
    click("animations", cx);
    assert!(cx.update(|_, cx| cx.reduce_motion()));
    let store = Store::open(Some(folders.config.path().to_owned()));
    assert_eq!(store.preferences().look.animations, Some(false));
    click("animations", cx);
    assert!(!cx.update(|_, cx| cx.reduce_motion()));
}
