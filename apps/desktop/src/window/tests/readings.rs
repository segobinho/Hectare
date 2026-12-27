//! Salvar, abrir e comparar leituras pela janela.

use super::{Folders, click, exists, folders, open, page, press, settle};
use crate::window::{Main, Page};
use gpui_kit::{Entity, TestAppContext, VisualTestContext, test::TestWindowExt as _};
use hectare_core::{ItemPath, Timestamp};
use hectare_session::Content;
use hectare_snapshot::{Details, Library, VolumeInfo};
use hectare_testkit::nested::{dir, file};
use jiff::tz::TimeZone;
use std::{fs, path::PathBuf};

fn library(folders: &Folders) -> Library {
    Library::new(folders.config.path().join("leituras"))
}

/// Uma leitura da mesma pasta, feita há muito tempo: `fotos/mar` era menor, e
/// `antigo` ainda existia.
fn old_reading(folders: &Folders) -> PathBuf {
    let root = folders.data.path().to_string_lossy().into_owned();
    let items = [dir("fotos", vec![file("mar", 4096)]), file("antigo", 8192)];
    let tree = hectare_testkit::nested::tree_at(root.as_bytes(), &items).unwrap();
    let details = Details {
        taken: Timestamp::from_unix(1_700_000_000).unwrap(),
        volume: VolumeInfo::default(),
    };
    let saved = library(folders).add(&tree, details, &TimeZone::UTC);
    saved.unwrap().path
}

fn read(folders: &Folders, main: &Entity<Main>, cx: &mut VisualTestContext) {
    let path = folders.data.path().to_owned();
    main.update(cx, |main, cx| {
        main.reader.update(cx, |reader, cx| reader.read(path, cx));
    });
    settle(cx);
}

fn is_dated(main: &Entity<Main>, cx: &VisualTestContext) -> bool {
    main.read_with(cx, |main, cx| main.session.read(cx).taken().is_some())
}

#[gpui_kit::test]
fn the_first_time_offers_to_save(cx: &mut TestAppContext) {
    let folders = folders();
    let (main, cx) = open(folders.config.path(), cx);
    read(&folders, &main, cx);
    click("tab-compare", cx);
    assert_eq!(page(&main, cx), Page::Compare);
    assert!(!exists("view-files", cx));
    click("save-first", cx);
    assert_eq!(library(&folders).list().unwrap().len(), 1);
    // Agora há com o que comparar, e nada mudou.
    assert!(exists("side-before", cx));
    assert!(exists("view-files", cx));
    click("close-shelf", cx);
    assert!(!exists("close-shelf", cx));
}

#[gpui_kit::test]
fn an_old_reading_cannot_be_cleaned(cx: &mut TestAppContext) {
    let folders = folders();
    old_reading(&folders);
    let (main, cx) = open(folders.config.path(), cx);
    click("open-saved", cx);
    assert_eq!(page(&main, cx), Page::Saved);
    cx.update(|window, cx| window.click(("open-saved", 0_usize), cx));
    settle(cx);
    assert_eq!(page(&main, cx), Page::Explore);
    assert!(is_dated(&main, cx));
    for hidden in ["read-again", "open-cleanup", "toggle-cleanup"] {
        assert!(!exists(hidden, cx), "{hidden}");
    }
    // Todas as telas dizem de quando são os números.
    for tab in [
        "tab-search",
        "tab-kinds",
        "tab-ages",
        "tab-issues",
        "tab-compare",
    ] {
        click(tab, cx);
        assert!(exists("read-now", cx), "{tab}");
    }
    click("tab-explore", cx);
    assert!(exists("read-now", cx));
    // Nem pelo teclado, em nenhuma tela.
    press("down", cx);
    press("delete", cx);
    click("tab-largest", cx);
    assert!(exists("read-now", cx));
    press("down", cx);
    press("delete", cx);
    main.read_with(cx, |main, cx| {
        assert!(main.session.read(cx).cleanup().is_empty());
        assert!(!main.cleaner.read(cx).is_busy());
    });
    click("read-now", cx);
    assert!(!is_dated(&main, cx));
    assert!(exists("read-again", cx));
}

#[gpui_kit::test]
fn compares_an_old_reading_with_now(cx: &mut TestAppContext) {
    let folders = folders();
    old_reading(&folders);
    let (main, cx) = open(folders.config.path(), cx);
    click("open-saved", cx);
    cx.update(|window, cx| window.click(("open-saved", 0_usize), cx));
    settle(cx);
    click("tab-compare", cx);
    assert!(exists("compare-now", cx));
    click("compare-with-now", cx);
    assert_eq!(page(&main, cx), Page::Compare);
    assert!(!is_dated(&main, cx));
    assert!(exists("side-before", cx));
    // Entrar em uma pasta vale para a janela inteira.
    press("down", cx);
    press("enter", cx);
    main.read_with(cx, |main, cx| {
        let folder = main.session.read(cx).folder().clone();
        assert_eq!(folder, ItemPath::root().child(b"fotos"));
    });
    press("backspace", cx);
    click("view-files", cx);
    assert!(exists("kind-gone", cx));
    click("view-treemap", cx);
    assert!(exists("see-gone", cx));
    click("see-gone", cx);
    assert!(exists("kind-gone", cx));
    // Ler de novo a partir daqui continua aqui.
    press("f5", cx);
    assert_eq!(page(&main, cx), Page::Compare);
}

#[gpui_kit::test]
fn deleting_a_reading_asks_first_and_keeps_the_files(cx: &mut TestAppContext) {
    let folders = folders();
    let path = old_reading(&folders);
    let (main, cx) = open(folders.config.path(), cx);
    click("open-saved", cx);
    let remove = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| window.click(("remove-saved", 0_usize), cx));
        settle(cx);
    };
    remove(cx);
    click("give-up", cx);
    assert!(path.exists());
    remove(cx);
    click("confirm-remove", cx);
    assert!(!path.exists());
    assert!(folders.data.path().join("texto").exists());
    press("escape", cx);
    assert_eq!(page(&main, cx), Page::Home);
}

#[gpui_kit::test]
fn a_damaged_file_says_so_and_changes_nothing(cx: &mut TestAppContext) {
    let folders = folders();
    let path = old_reading(&folders);
    let (main, cx) = open(folders.config.path(), cx);
    read(&folders, &main, cx);
    let bytes = fs::read(&path).unwrap();
    // O resumo, no começo, ainda abre. O resto foi cortado.
    fs::write(&path, &bytes[..bytes.len() - 8]).unwrap();
    click("tab-compare", cx);
    assert!(exists("side-before", cx));
    main.read_with(cx, |main, cx| {
        assert!(matches!(main.session.read(cx).content(), Content::Ready(_)));
    });
    assert!(!exists("change-list", cx));
}
