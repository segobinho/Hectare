use super::{Decision, Ignored};
use std::path::{Path, PathBuf, absolute};

/// Decisão para cada nome de um caminho, a partir da raiz.
fn walk(ignored: &Ignored, names: &[&str]) -> Vec<Decision> {
    let mut spot = ignored.start();
    let mut decisions = Vec::new();
    for name in names {
        let decision = ignored.decide(spot, name.as_bytes());
        decisions.push(decision);
        spot = match decision {
            Decision::Read(spot) => spot,
            Decision::Skip => break,
        };
    }
    decisions
}

fn is_skipped(ignored: &Ignored, names: &[&str]) -> bool {
    walk(ignored, names).last() == Some(&Decision::Skip)
}

fn prepare(paths: &[&str]) -> Ignored {
    let root = absolute("/dados").unwrap();
    let paths: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
    Ignored::new(&root, &paths)
}

#[test]
fn only_the_exact_folder_is_skipped() {
    let ignored = prepare(&["/dados/a/b", "/dados/c/"]);
    assert!(is_skipped(&ignored, &["a", "b"]));
    assert!(is_skipped(&ignored, &["c"]));
    for names in [
        &["a"][..],
        &["b"],
        &["a", "c"],
        &["a", "bb"],
        &["x", "a", "b"],
    ] {
        assert!(!is_skipped(&ignored, names), "{names:?}");
    }
}

#[test]
fn folders_outside_the_path_are_not_compared() {
    let ignored = prepare(&["/dados/a/b"]);
    assert_eq!(walk(&ignored, &["x"]), [Decision::Read(None)]);
}

#[test]
fn other_places_and_the_root_itself_do_not_count() {
    let ignored = prepare(&["/dados", "/outra/a", "/", "/dados2/a"]);
    assert_eq!(ignored.start(), None);
    assert_eq!(walk(&ignored, &["a"]), [Decision::Read(None)]);
}

#[test]
fn a_folder_inside_an_ignored_one_changes_nothing() {
    for paths in [["/dados/a", "/dados/a/b"], ["/dados/a/b", "/dados/a"]] {
        assert!(is_skipped(&prepare(&paths), &["a"]));
    }
}

#[test]
fn compares_names_as_the_system_does() {
    let ignored = prepare(&["/dados/Música"]);
    assert_eq!(is_skipped(&ignored, &["mÚSICA"]), cfg!(windows));
}

#[cfg(windows)]
#[test]
fn accepts_a_whole_disk_as_root() {
    let paths = [PathBuf::from(r"c:\Windows"), PathBuf::from(r"D:\Windows")];
    assert!(is_skipped(
        &Ignored::new(Path::new(r"C:\"), &paths),
        &["Windows"]
    ));
    let share = Path::new(r"\\casa\fotos");
    let paths = [PathBuf::from(r"\\casa\fotos\2020")];
    assert!(is_skipped(&Ignored::new(share, &paths), &["2020"]));
}

#[cfg(not(windows))]
#[test]
fn accepts_the_whole_system_as_root() {
    let paths = [PathBuf::from("/proc")];
    assert!(is_skipped(&Ignored::new(Path::new("/"), &paths), &["proc"]));
}
