use super::{NativeReader, open_dir};
use crate::sys::{DirReader, Found, portable::PortableReader};
use std::{collections::BTreeMap, fs, ops::ControlFlow, path::Path};

/// Tudo que um leitor diz sobre uma pasta, pelo nome.
fn listed<R: DirReader>(reader: &R, dir: &Path) -> BTreeMap<Vec<u8>, String> {
    let mut found = BTreeMap::new();
    let mut buffer = R::Buffer::default();
    let mut visit = |item: Found<'_>| {
        let text = format!("{item:?}");
        let name = match item {
            Found::Dir { name } | Found::Leaf { name, .. } => name.to_vec(),
            Found::Problem { .. } => panic!("{text}"),
        };
        assert!(found.insert(name, text).is_none());
        ControlFlow::Continue(())
    };
    reader.read(dir, &mut buffer, &mut visit).unwrap();
    found
}

fn check(dir: &Path) -> usize {
    let native = listed(&NativeReader::new(dir).unwrap(), dir);
    let portable = PortableReader::new(&fs::metadata(dir).unwrap());
    assert_eq!(native, listed(&portable, dir));
    native.len()
}

#[test]
fn agrees_with_the_portable_reader() {
    let root = tempfile::TempDir::new().unwrap();
    let path = |name: &str| root.path().join(name);
    fs::write(path("arquivo"), vec![1; 10_000]).unwrap();
    fs::hard_link(path("arquivo"), path("outro nome")).unwrap();
    fs::create_dir(path("pasta")).unwrap();
    std::os::unix::fs::symlink("nada", path("link")).unwrap();
    fs::hard_link(path("link"), path("link 2")).unwrap();
    let _socket = std::os::unix::net::UnixListener::bind(path("tomada")).unwrap();
    assert_eq!(check(root.path()), 6);
    // Pastas do sistema, com outros volumes e itens especiais.
    assert!(check(Path::new("/")) > 5);
    assert!(check(Path::new("/dev")) > 5);
    assert!(check(Path::new("/etc")) > 5);
}

#[test]
fn a_large_folder_needs_many_calls() {
    let root = tempfile::TempDir::new().unwrap();
    for index in 0..5000 {
        fs::write(root.path().join(format!("arquivo {index}")), "").unwrap();
    }
    assert_eq!(check(root.path()), 5000);
}

#[test]
fn a_file_is_not_opened_as_a_folder() {
    let file = tempfile::NamedTempFile::new().unwrap();
    assert!(open_dir(file.path()).is_err());
    let long = Path::new("/").join("x/".repeat(3000));
    assert_eq!(
        open_dir(&long).unwrap_err().kind(),
        std::io::ErrorKind::NotFound
    );
}
