use super::{EXTENSION, Library, PREFIX, Saved, UNFINISHED, file_name, save};
use crate::{Details, Info, ReadError, VolumeInfo};
use hectare_core::{ByteSize, Timestamp, Tree};
use hectare_testkit::nested::{self, file};
use jiff::tz::{TimeZone, offset};
use std::{
    fs::{self, File},
    time::{Duration, SystemTime},
};

fn details(taken: i64) -> Details {
    Details {
        taken: Timestamp::from_unix(taken).unwrap(),
        volume: VolumeInfo {
            id: None,
            space: None,
        },
    }
}

fn tree(size: u64) -> Tree {
    nested::tree(&[file("a", size)]).unwrap()
}

fn zone() -> TimeZone {
    TimeZone::fixed(offset(-3))
}

#[test]
fn lists_from_newest_to_oldest() {
    let folder = tempfile::tempdir().unwrap();
    let library = Library::new(folder.path().join("ainda não existe"));
    assert_eq!(library.list().unwrap(), []);
    let old = library
        .add(&tree(1), details(1_000_000_000), &zone())
        .unwrap();
    let new = library
        .add(&tree(2), details(1_700_000_000), &zone())
        .unwrap();
    // Duas no mesmo minuto não se atropelam.
    let same = library
        .add(&tree(3), details(1_700_000_001), &zone())
        .unwrap();
    assert!(same.path.to_string_lossy().ends_with(" (2).hectare"));
    fs::write(library.folder().join("estragado.hectare"), b"nada").unwrap();
    fs::write(library.folder().join("anotação.txt"), b"nada").unwrap();
    assert_eq!(library.list().unwrap(), [same, new.clone(), old]);
    assert_eq!(new.info.disk, ByteSize::new(2));
    assert_eq!(new.bytes, fs::metadata(&new.path).unwrap().len());
}

#[test]
fn a_failed_save_keeps_the_old_file() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("a.hectare");
    save(&path, &tree(1), details(5)).unwrap();
    let before = fs::read(&path).unwrap();
    save(&path, &tree(9), details(5)).unwrap();
    assert_ne!(fs::read(&path).unwrap(), before);

    // Uma pasta com o nome do arquivo impede a troca no último passo.
    let taken = folder.path().join("pasta.hectare");
    fs::create_dir(&taken).unwrap();
    fs::write(taken.join("dentro"), b"x").unwrap();
    save(&taken, &tree(1), details(5)).unwrap_err();
    assert_eq!(fs::read(taken.join("dentro")).unwrap(), b"x");
    let left = fs::read_dir(folder.path()).unwrap().count();
    assert_eq!(left, 2, "sobrou um arquivo temporário");
    save(&folder.path().join("não existe/a"), &tree(1), details(5)).unwrap_err();
}

#[test]
fn only_old_unfinished_files_are_swept() {
    let folder = tempfile::tempdir().unwrap();
    let library = Library::new(folder.path().to_owned());
    let unfinished = |name: &str, age: Duration| {
        let path = folder.path().join(name);
        let time = SystemTime::now() - age;
        File::create(&path).unwrap().set_modified(time).unwrap();
        path
    };
    let day = Duration::from_hours(25);
    let old = unfinished(&format!("{PREFIX}abc{UNFINISHED}"), day);
    let recent = unfinished(&format!("{PREFIX}def{UNFINISHED}"), Duration::ZERO);
    let other = unfinished("da pessoa.tmp", day);
    library.add(&tree(1), details(5), &zone()).unwrap();
    assert!(!old.exists());
    assert!(recent.exists() && other.exists());
}

#[test]
fn the_name_of_the_file_helps_to_find_it() {
    let name = |root: &str| {
        let info = Info {
            root: root.into(),
            ..Info::of(&tree(1), details(1_766_000_000))
        };
        file_name(&info, &zone())
    };
    assert_eq!(name("C:\\"), "C 2025-12-17 16-33");
    assert_eq!(name("C:\\Users\\Ana"), "Ana 2025-12-17 16-33");
    assert_eq!(name("/"), "raiz 2025-12-17 16-33");
    assert_eq!(name("/dados/a:b\n?"), "ab 2025-12-17 16-33");
    assert_eq!(name("/dados/..."), "pasta 2025-12-17 16-33");
    assert!(name(&"x".repeat(500)).len() < 60);
}

#[test]
fn a_missing_file_is_a_system_error() {
    let path = std::env::temp_dir().join(format!("não existe.{EXTENSION}"));
    assert!(matches!(Saved::open(path), Err(ReadError::Io(_))));
}

#[test]
fn deletes_only_what_is_in_the_folder() {
    let folder = tempfile::tempdir().unwrap();
    let library = Library::new(folder.path().join("leituras"));
    let saved = library.add(&tree(1), details(5), &zone()).unwrap();
    let kept = [
        folder.path().join("fora.hectare"),
        library.folder().join("anotação.txt"),
    ];
    for path in &kept {
        fs::write(path, b"x").unwrap();
        assert!(!library.has(path));
        let error = library.remove(path).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
        assert!(path.exists());
    }
    // Um caminho que sai da pasta pelo meio também é recusado.
    let sneaky = library.folder().join("..").join("fora.hectare");
    library.remove(&sneaky).unwrap_err();
    assert!(kept[0].exists());

    assert!(library.has(&saved.path));
    library.remove(&saved.path).unwrap();
    assert!(!saved.path.exists());
    // Outro programa já pode ter excluído.
    library.remove(&saved.path).unwrap();
}
