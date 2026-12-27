use super::{Changes, rescan};
use crate::{Control, Options, ScanError, scan};
use hectare_core::{Completeness, ItemPath, Tree};
use hectare_testkit::{
    compare::{check_rules, totals},
    denied::Denied,
};
use std::{fs, path::Path};
use tempfile::TempDir;

fn options() -> Options {
    Options {
        updatable: true,
        ..Options::default()
    }
}

fn read(root: &Path) -> Tree {
    scan(root, &options(), &Control::new()).unwrap().tree
}

fn at(path: &str) -> ItemPath {
    let names = path.split('/').filter(|name| !name.is_empty());
    names.fold(ItemPath::root(), |path, name| path.child(name.as_bytes()))
}

fn listings(paths: &[&str]) -> Changes {
    Changes {
        listings: paths.iter().map(|path| at(path)).collect(),
        ..Changes::default()
    }
}

fn update(tree: &Tree, changes: &Changes) -> Tree {
    let tree = rescan(tree, changes, &options(), &Control::new());
    let tree = tree.unwrap().unwrap();
    check_rules(&tree);
    tree
}

/// Grava arquivos com o tamanho do próprio nome vezes mil.
fn write(root: &Path, files: &[&str]) {
    for file in files {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![1; file.len() * 1000]).unwrap();
    }
}

fn size(tree: &Tree, path: &str) -> u64 {
    let id = tree.find(&at(path)).unwrap();
    tree.get(id).unwrap().logical().bytes()
}

#[test]
fn only_the_folders_asked_are_read() {
    let root = TempDir::new().unwrap();
    write(root.path(), &["a/x", "a/dentro/y", "b/z"]);
    let tree = read(root.path());
    write(root.path(), &["a/novo", "a/dentro/oculto", "b/outro"]);
    let updated = update(&tree, &listings(&["a"]));
    assert!(updated.find(&at("a/novo")).is_some());
    // Estas duas mudaram, mas ninguém pediu para olhar.
    assert!(updated.find(&at("a/dentro/oculto")).is_none());
    assert!(updated.find(&at("b/outro")).is_none());
    let updated = update(&updated, &listings(&["a/dentro", "b"]));
    assert_eq!(totals(&updated), totals(&read(root.path())));
}

#[test]
fn a_new_folder_is_read_to_the_end() {
    let root = TempDir::new().unwrap();
    write(root.path(), &["a/x"]);
    let tree = read(root.path());
    write(root.path(), &["novo/1/2/3", "a/n/m"]);
    let updated = update(&tree, &listings(&["", "a"]));
    assert_eq!(totals(&updated), totals(&read(root.path())));
}

#[test]
fn an_unknown_address_leads_to_the_nearest_folder() {
    let root = TempDir::new().unwrap();
    write(root.path(), &["a/x"]);
    let tree = read(root.path());
    write(root.path(), &["a/n/m/o", "a/n/p"]);
    let updated = update(&tree, &listings(&["a/n/m"]));
    assert_eq!(totals(&updated), totals(&read(root.path())));
    fs::remove_dir_all(root.path().join("a/n")).unwrap();
    let mut changes = Changes::folder(at("a/n/m/nada"));
    changes.listings.insert(at("a"));
    let updated = update(&updated, &changes);
    assert_eq!(totals(&updated), totals(&read(root.path())));
}

#[test]
fn a_folder_replaced_by_another_with_the_same_name() {
    let root = TempDir::new().unwrap();
    write(root.path(), &["a/x", "fora/a/dentro/y"]);
    let tree = read(root.path());
    fs::remove_dir_all(root.path().join("a")).unwrap();
    fs::rename(root.path().join("fora/a"), root.path().join("a")).unwrap();
    let mut changes = listings(&["", "fora"]);
    changes.folders.insert(at("a"));
    let updated = update(&tree, &changes);
    assert_eq!(totals(&updated), totals(&read(root.path())));
}

#[test]
fn a_whole_folder_can_be_read_again() {
    let root = TempDir::new().unwrap();
    write(root.path(), &["a/x", "a/b/c/y", "d/z"]);
    let tree = read(root.path());
    write(root.path(), &["a/b/c/novo", "a/b/n", "d/n"]);
    fs::remove_file(root.path().join("a/x")).unwrap();
    let updated = update(&tree, &Changes::folder(at("a")));
    assert_eq!(size(&updated, "d"), size(&tree, "d"));
    let updated = update(&updated, &Changes::folder(ItemPath::root()));
    assert_eq!(totals(&updated), totals(&read(root.path())));
}

#[test]
fn a_folder_that_vanished_waits_for_the_one_above() {
    let root = TempDir::new().unwrap();
    write(root.path(), &["a/b/x"]);
    let tree = read(root.path());
    fs::remove_dir_all(root.path().join("a")).unwrap();
    let kept = update(&tree, &listings(&["a/b"]));
    assert_eq!(totals(&kept), totals(&tree));
    let updated = update(&kept, &listings(&["a/b", "a", ""]));
    assert_eq!(totals(&updated), totals(&read(root.path())));
}

#[test]
fn ignored_folders_stay_out() {
    let root = TempDir::new().unwrap();
    write(root.path(), &["a/fora/x", "a/y"]);
    let options = Options {
        ignored: vec![root.path().join("a/fora")],
        ..options()
    };
    let control = Control::new();
    let tree = scan(root.path(), &options, &control).unwrap().tree;
    write(root.path(), &["a/fora/n", "a/n"]);
    let ignored = rescan(&tree, &listings(&["a/fora"]), &options, &control);
    assert!(ignored.unwrap().is_none());
    for changes in [listings(&["a"]), Changes::folder(at("a"))] {
        let updated = rescan(&tree, &changes, &options, &control);
        let updated = updated.unwrap().unwrap();
        let again = scan(root.path(), &options, &control).unwrap().tree;
        assert_eq!(totals(&updated), totals(&again));
    }
}

#[test]
fn a_file_with_several_names_is_followed_by_any_of_them() {
    let root = TempDir::new().unwrap();
    write(root.path(), &["a/original", "b/outro"]);
    let tree = read(root.path());
    fs::hard_link(root.path().join("a/original"), root.path().join("b/nome")).unwrap();
    let linked = update(&tree, &listings(&["b"]));
    assert_eq!(totals(&linked), totals(&read(root.path())));
    fs::write(root.path().join("b/nome"), vec![1; 300_000]).unwrap();
    let grown = update(&linked, &listings(&["b"]));
    let expected = read(root.path());
    assert_eq!(grown.root().disk(), expected.root().disk());
    assert_eq!(grown.root().logical(), expected.root().logical());
    fs::remove_file(root.path().join("a/original")).unwrap();
    let alone = update(&grown, &listings(&["a"]));
    let expected = read(root.path());
    assert_eq!(alone.root().logical(), expected.root().logical());
    assert_eq!(size(&alone, "b"), size(&expected, "b"));
}

#[test]
fn a_link_in_the_place_of_a_folder_is_not_followed() {
    let (root, away) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    write(root.path(), &["a/b/x"]);
    write(away.path(), &["longe/y"]);
    let tree = read(root.path());
    fs::remove_dir_all(root.path().join("a")).unwrap();
    let link = root.path().join("a");
    #[cfg(windows)]
    assert!(
        std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([&link, away.path()])
            .output()
            .unwrap()
            .status
            .success()
    );
    #[cfg(unix)]
    std::os::unix::fs::symlink(away.path(), link).unwrap();
    let mut changes = Changes::folder(at("a"));
    changes.listings.extend([at(""), at("a/b")]);
    let control = Control::new();
    let updated = rescan(&tree, &changes, &options(), &control);
    let updated = updated.unwrap().unwrap();
    assert_eq!(totals(&updated), totals(&read(root.path())));
    assert_eq!(control.progress().items, 1);
}

#[test]
fn a_denied_folder_keeps_the_old_value() {
    let root = TempDir::new().unwrap();
    write(root.path(), &["a/fechada/x", "a/y"]);
    let tree = read(root.path());
    let closed = root.path().join("a/fechada");
    let _denied = Denied::new(&closed);
    fs::write(root.path().join("a/n"), "123").unwrap();
    for changes in [
        Changes::folder(at("a")),
        listings(&["a", "a/fechada"]),
        Changes::folder(at("a/fechada")),
    ] {
        let updated = update(&tree, &changes);
        assert_eq!(size(&updated, "a/fechada"), size(&tree, "a/fechada"));
        assert_eq!(updated.root().completeness(), Completeness::Complete);
    }
}

#[test]
fn a_missing_root_is_an_error() {
    let root = TempDir::new().unwrap();
    write(root.path(), &["a/x"]);
    let tree = read(root.path());
    drop(root);
    let error = rescan(&tree, &listings(&["a"]), &options(), &Control::new());
    assert!(matches!(error, Err(ScanError::Root { .. })));
}

#[test]
fn a_cancelled_update_changes_nothing() {
    let root = TempDir::new().unwrap();
    write(root.path(), &["a/x"]);
    let tree = read(root.path());
    let control = Control::new();
    control.cancel();
    let updated = rescan(&tree, &listings(&["a"]), &options(), &control);
    assert!(updated.unwrap().is_none());
}

/// Um programa antigo pode gravar pelo nome curto, e é ele que vem no aviso.
#[cfg(windows)]
#[test]
fn a_short_name_leads_to_the_same_folder() {
    let root = TempDir::new().unwrap();
    write(root.path(), &["pasta de nome comprido/x"]);
    let long = root.path().join("pasta de nome comprido");
    let output = std::process::Command::new("cmd")
        .args(["/d", "/c", "for %I in (.) do @echo %~snI"])
        .current_dir(&long)
        .output()
        .unwrap();
    let short = String::from_utf8(output.stdout).unwrap();
    let short = short.trim();
    if !short.contains('~') {
        eprintln!("este disco não cria nomes curtos");
        return;
    }
    let tree = read(root.path());
    write(root.path(), &["pasta de nome comprido/novo"]);
    let updated = update(&tree, &listings(&[short]));
    assert!(updated.find(&at("pasta de nome comprido/novo")).is_some());
}
