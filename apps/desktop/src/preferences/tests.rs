use super::{DAMAGED, FILE, Preferences, Store};
use hectare_design::{Language, Look, Mode, Zoom};
use hectare_explore_ui::{ChartKind, Coloring};
use std::fs;

fn other() -> Preferences {
    let mut preferences = Preferences {
        look: Look {
            theme: "blueprint".into(),
            mode: Mode::Light,
            zoom: Zoom::Large,
            language: Language::English,
            animations: Some(false),
        },
        ..Preferences::default()
    };
    preferences.reading.fast_read = false;
    preferences.explore.chart = ChartKind::Sunburst;
    preferences.explore.coloring = Coloring::Age;
    preferences.explore.table_width = 500;
    preferences.reading.ignored.push("/dados".into());
    preferences
}

#[test]
fn what_was_chosen_comes_back() {
    let folder = tempfile::tempdir().unwrap();
    // A pasta ainda não existe no primeiro uso.
    let folder = folder.path().join("Hectare");
    let mut store = Store::open(Some(folder.clone()));
    assert_eq!(store.preferences(), &Preferences::default());
    assert_eq!(store.damage(), None);
    store.change(other()).unwrap().run().unwrap();
    assert!(store.change(other()).is_none(), "nada mudou");
    assert_eq!(Store::open(Some(folder.clone())).preferences(), &other());
    let files: Vec<_> = fs::read_dir(folder).unwrap().collect();
    assert_eq!(files.len(), 1, "o arquivo provisório não fica para trás");
}

#[test]
fn a_damaged_file_is_kept_aside() {
    let folder = tempfile::tempdir().unwrap();
    for damaged in [
        "{ \"look\": ",
        "7",
        "{ \"look\": { \"zoom\": \"enorme\" } }",
        "",
    ] {
        fs::write(folder.path().join(FILE), damaged).unwrap();
        let store = Store::open(Some(folder.path().to_owned()));
        assert_eq!(store.preferences(), &Preferences::default());
        let backup = store.damage().unwrap().backup.clone().unwrap();
        assert_eq!(backup, folder.path().join(DAMAGED));
        assert_eq!(fs::read_to_string(backup).unwrap(), damaged);
    }
}

#[test]
fn missing_and_unknown_fields_are_accepted() {
    let folder = tempfile::tempdir().unwrap();
    let text = r#"{ "look": { "mode": "light", "cor": 1 }, "futuro": true }"#;
    fs::write(folder.path().join(FILE), text).unwrap();
    let store = Store::open(Some(folder.path().to_owned()));
    assert_eq!(store.damage(), None);
    let expected = Look {
        mode: Mode::Light,
        ..Look::default()
    };
    assert_eq!(store.preferences().look, expected);
}

#[test]
fn without_a_folder_nothing_is_written() {
    let mut store = Store::open(None);
    assert!(store.change(other()).is_none());
    assert_eq!(store.preferences(), &other());
    assert_eq!(store.themes_folder(), None);
}
