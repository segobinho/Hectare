//! A janela enquanto o disco muda.

use super::{click, exists, folders, open, page, press, read_data, results, settle, with_a_list};
use crate::window::{Main, Page};
use gpui_kit::{Entity, TestAppContext, VisualTestContext};
use hectare_core::{ByteSize, ItemPath};
use hectare_explore_ui::ReadFolder;
use hectare_session::Content;
use std::{
    fs, thread,
    time::{Duration, Instant},
};

/// Quanto esperar por um aviso do sistema. Em geral chega em milissegundos.
const LIMIT: Duration = Duration::from_secs(20);

/// Deixa passar tempo para um aviso do sistema chegar e ser atendido.
fn step(cx: &mut VisualTestContext) {
    thread::sleep(Duration::from_millis(10));
    cx.executor().advance_clock(Duration::from_millis(250));
    settle(cx);
}

fn wait(cx: &mut VisualTestContext, mut done: impl FnMut(&mut VisualTestContext) -> bool) {
    let start = Instant::now();
    while !done(cx) {
        assert!(start.elapsed() < LIMIT, "não aconteceu");
        step(cx);
    }
}

fn path(name: &str) -> ItemPath {
    ItemPath::root().child(name.as_bytes())
}

fn size(main: &Entity<Main>, name: &str, cx: &VisualTestContext) -> Option<ByteSize> {
    main.read_with(cx, |main, cx| {
        let Content::Ready(tree) = main.session.read(cx).content() else {
            return None;
        };
        Some(tree.get(tree.find(&path(name))?)?.logical())
    })
}

fn selected(main: &Entity<Main>, cx: &VisualTestContext) -> Option<ItemPath> {
    main.read_with(cx, |main, cx| main.selected(cx))
}

#[gpui_kit::test]
fn the_results_follow_the_disk_and_keep_the_selection(cx: &mut TestAppContext) {
    let folders = folders();
    let (main, cx) = open(folders.config.path(), cx);
    read_data(cx);
    press("ctrl-f", cx);
    press("down", cx);
    press("down", cx);
    let text = path("texto");
    assert_eq!(selected(&main, cx), Some(text.clone()));
    // Entra acima dele, e por isso a linha muda.
    fs::write(folders.data.path().join("novo"), [0; 50_000]).unwrap();
    wait(cx, |cx| results(cx) == 3);
    assert_eq!(selected(&main, cx), Some(text.clone()));

    // O que muda com a tela fora da vista aparece na volta.
    click("tab-explore", cx);
    fs::remove_file(folders.data.path().join("novo")).unwrap();
    wait(cx, |cx| size(&main, "novo", cx).is_none());
    click("tab-search", cx);
    assert_eq!(results(cx), 2);
    assert_eq!(selected(&main, cx), Some(text));
}

#[gpui_kit::test]
fn nothing_changes_behind_the_question(cx: &mut TestAppContext) {
    let folders = folders();
    let (main, cx) = with_a_list(&folders, cx);
    click("open-cleanup", cx);
    click("delete", cx);
    fs::write(folders.data.path().join("texto"), [0; 7]).unwrap();
    for _ in 0..20 {
        step(cx);
    }
    assert_eq!(size(&main, "texto", cx), Some(ByteSize::new(5000)));
    press("escape", cx);
    wait(cx, |cx| size(&main, "texto", cx) == Some(ByteSize::new(7)));
    assert_eq!(page(&main, cx), Page::Cleanup);
    assert!(folders.data.path().join("fotos/mar").exists());
}

#[gpui_kit::test]
fn the_sign_appears_only_while_the_disk_is_followed(cx: &mut TestAppContext) {
    let folders = folders();
    let (main, cx) = open(folders.config.path(), cx);
    assert!(!exists("following", cx));
    read_data(cx);
    assert!(exists("following", cx));
    click("tab-issues", cx);
    assert!(exists("following", cx));
    let set = |on: bool, cx: &mut VisualTestContext| {
        click("open-settings", cx);
        assert!(!exists("following", cx));
        click("section-reading", cx);
        click("follow", cx);
        click("back", cx);
        let preferences = main.read_with(cx, |main, cx| main.reader.read(cx).preferences().clone());
        assert_eq!(preferences.follow, on);
    };
    set(false, cx);
    assert!(!exists("following", cx));
    // Mesmo desligado, dá para pedir uma pasta.
    fs::write(folders.data.path().join("fotos/mar"), [0; 9]).unwrap();
    cx.dispatch_action(ReadFolder(path("fotos")));
    settle(cx);
    assert_eq!(size(&main, "fotos", cx), Some(ByteSize::new(9)));
    set(true, cx);
    assert!(exists("following", cx));
}
