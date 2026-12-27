use super::{DEFAULT_THEME, Library, signature};
use crate::theme::{Mode, Palette, ThemeProblem};
use std::fs;

#[test]
fn built_in_themes_are_valid() {
    let library = Library::load(None);
    assert_eq!(library.failures, []);
    let ids: Vec<_> = library.themes.iter().map(|entry| &*entry.id).collect();
    assert_eq!(ids, ["aerial", "graphite", "blueprint", "contrast"]);
    assert!(library.get(DEFAULT_THEME).is_some());
}

/// As regras de cor do guia visual.
#[test]
fn built_in_themes_are_readable() {
    for entry in Library::load(None).themes {
        for mode in [Mode::Light, Mode::Dark] {
            let Palette {
                bar,
                bar_text,
                bar_muted,
                bar_border,
                bar_success,
                bar_warning,
                background,
                panel,
                text,
                muted,
                border,
                accent,
                accent_text,
                selection,
                selection_text,
                fill,
                focus,
                success,
                warning,
                danger,
                danger_text,
                kinds,
                ..
            } = *entry.theme.palette(mode);
            let at_least = |name, one: crate::color::Color, two, limit| {
                let contrast = one.contrast(two);
                let id = &entry.id;
                assert!(contrast >= limit, "{id} {mode:?} {name}: {contrast:.2}");
            };
            for (name, one, two) in [
                ("texto", text, background),
                ("texto no painel", text, panel),
                ("secundário", muted, background),
                ("secundário no painel", muted, panel),
                ("barra", bar_text, bar),
                ("barra secundário", bar_muted, bar),
                ("destaque", accent_text, accent),
                ("seleção", selection_text, selection),
                ("deu certo", success, background),
                ("atenção", warning, background),
                ("perigo", danger, background),
                ("botão de perigo", danger_text, danger),
            ] {
                at_least(name, one, two, 4.5);
            }
            for (name, one, two) in [
                ("borda", border, background),
                ("borda da barra", bar_border, bar),
                ("deu certo na barra", bar_success, bar),
                ("atenção na barra", bar_warning, bar),
                ("tamanho", fill, panel),
                ("foco", focus, background),
            ] {
                at_least(name, one, two, 3.);
            }
            for kind in kinds {
                at_least("tipo", kind, background, 3.);
            }
        }
    }
}

#[test]
fn reads_the_folder_and_keeps_going_after_an_error() {
    let folder = tempfile::tempdir().unwrap();
    let good = include_str!("../../assets/themes/graphite.json");
    let write = |name: &str, text: &str| fs::write(folder.path().join(name), text).unwrap();
    write("meu.json", &format!("\u{FEFF}{good}"));
    write("ruim.json", "{\n\"name\": \"x");
    write("aerial.json", good);
    write("leia-me.txt", "isto não é um tema");
    fs::write(folder.path().join("bytes.json"), [0xFF, 0xFE]).unwrap();

    let library = Library::load(Some(folder.path()));
    assert_eq!(library.themes.len(), 5);
    assert_eq!(library.get("meu"), library.get("graphite"));
    // O arquivo da pessoa vale mais que o do programa.
    assert_eq!(library.get("aerial"), library.get("graphite"));
    let failures: Vec<_> = library
        .failures
        .iter()
        .map(|failure| (&*failure.file, failure.error.line, &failure.error.problem))
        .collect();
    assert_eq!(
        failures,
        [
            ("bytes.json", None, &ThemeProblem::Syntax),
            ("ruim.json", Some(2), &ThemeProblem::OpenQuote),
        ]
    );
}

#[test]
fn notices_changes_in_the_folder() {
    let folder = tempfile::tempdir().unwrap();
    let look = || signature(Some(folder.path()));
    let empty = look();
    fs::write(folder.path().join("a.json"), "1").unwrap();
    let one = look();
    assert_ne!(empty, one);
    assert_eq!(one, look());
    fs::write(folder.path().join("a.json"), "22").unwrap();
    assert_ne!(one, look());
    assert_eq!(signature(None), empty);
    assert_eq!(signature(Some(&folder.path().join("ausente"))), empty);
}
