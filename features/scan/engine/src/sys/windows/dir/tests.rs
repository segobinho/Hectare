use super::{Entry, ListBuffer, NativeReader, size_of_file};
use crate::sys::{DirReader, Found, Leaf, LeafKind, Links, portable::PortableReader};
use std::{
    collections::BTreeMap,
    fs,
    io::{Seek, SeekFrom, Write},
    ops::ControlFlow,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::TempDir;

/// O conteúdo de uma pasta. `None` é uma subpasta.
fn listed<R: DirReader>(reader: &R, dir: &Path) -> BTreeMap<Vec<u8>, Option<Leaf>> {
    let mut found = BTreeMap::new();
    let mut visit = |item: Found<'_>| {
        let (name, leaf) = match item {
            Found::Dir { name } => (name, None),
            Found::Leaf { name, leaf } => (name, Some(leaf)),
            Found::Problem { .. } => panic!("{item:?}"),
        };
        assert!(found.insert(name.to_vec(), leaf).is_none());
        ControlFlow::Continue(())
    };
    reader
        .read(dir, &mut R::Buffer::default(), &mut visit)
        .unwrap();
    found
}

fn root() -> (TempDir, PathBuf) {
    let root = TempDir::new().unwrap();
    let path = fs::canonicalize(root.path()).unwrap();
    (root, path)
}

fn native(dir: &Path) -> BTreeMap<Vec<u8>, Option<Leaf>> {
    listed(&NativeReader::new(dir).unwrap(), dir)
}

fn run(program: &str, args: &[&str], file: &Path) {
    // Estes programas não aceitam o formato `\\?\`.
    let file = file.to_string_lossy().replace(r"\\?\", "");
    let output = Command::new(program).args(args).arg(file).output().unwrap();
    assert!(output.status.success(), "{output:?}");
}

/// Compara tudo que os dois leitores informam.
fn check(dir: &Path) -> usize {
    let native = native(dir);
    let portable = listed(&PortableReader::new(&fs::metadata(dir).unwrap()), dir);
    assert!(native.keys().eq(portable.keys()));
    for (name, leaf) in &native {
        let seen = |leaf: Leaf| (leaf.kind, leaf.size.logical, leaf.modified);
        assert_eq!(leaf.map(seen), portable[name].map(seen), "{name:?}");
    }
    native.len()
}

#[test]
fn agrees_with_the_portable_reader() {
    let (_root, dir) = root();
    fs::write(dir.join("comum"), vec![1; 10_000]).unwrap();
    fs::write(dir.join("vazio"), "").unwrap();
    fs::write(dir.join("🦀 ação"), "x").unwrap();
    fs::write(dir.join("fim."), "x").unwrap();
    fs::create_dir(dir.join("pasta")).unwrap();
    let (link, target) = (dir.join("juncao"), dir.join("pasta"));
    let plain = |path: &Path| path.to_string_lossy().replace(r"\\?\", "");
    let junction = ["/C", "mklink", "/J", &plain(&link)].map(String::from);
    let args: Vec<&str> = junction.iter().map(String::as_str).collect();
    run("cmd", &args, &target);
    assert_eq!(check(&dir), 6);
    let kind = native(&dir)[&b"juncao"[..]].unwrap().kind;
    assert_eq!(kind, LeafKind::Link);
}

#[test]
fn a_large_folder_needs_many_calls() {
    let (_root, dir) = root();
    for index in 0..3000 {
        fs::write(dir.join(format!("um nome mais longo {index}")), "").unwrap();
    }
    assert_eq!(check(&dir), 3000);
}

#[test]
fn space_on_disk_is_exact() {
    let (_root, dir) = root();
    let content = b"abcdefgh".repeat(50_000);
    for name in ["comum", "ntfs", "wof", "fluxo"] {
        fs::write(dir.join(name), &content).unwrap();
    }
    run("compact", &["/c"], &dir.join("ntfs"));
    run("compact", &["/c", "/exe:lzx"], &dir.join("wof"));
    fs::write(dir.join("fluxo:outro"), &content).unwrap();
    fs::write(dir.join("vazio"), "").unwrap();
    let mut sparse = fs::File::create(dir.join("esparso")).unwrap();
    run("fsutil", &["sparse", "setflag"], &dir.join("esparso"));
    sparse.seek(SeekFrom::Start(50 << 20)).unwrap();
    sparse.write_all(b"fim").unwrap();
    drop(sparse);
    let holes = fs::File::create(dir.join("so buracos")).unwrap();
    run("fsutil", &["sparse", "setflag"], &dir.join("so buracos"));
    holes.set_len(50 << 20).unwrap();
    drop(holes);

    let found = native(&dir);
    for (name, leaf) in &found {
        let path = dir.join(str::from_utf8(name).unwrap());
        assert_eq!(leaf.unwrap().size, size_of_file(&path).unwrap(), "{path:?}");
    }
    let leaf = |name: &str| found[name.as_bytes()].unwrap();
    let len = content.len() as u64;
    assert_eq!(leaf("comum").size.logical, len);
    assert!(leaf("comum").size.disk >= len);
    for name in ["ntfs", "wof"] {
        let leaf = leaf(name);
        assert!(leaf.attributes.compressed, "{name}");
        assert!((1..len / 4).contains(&leaf.size.disk), "{name} {leaf:?}");
        assert_eq!(leaf.size.logical, len);
    }
    assert!(!leaf("comum").attributes.compressed);
    assert_eq!(leaf("vazio").size.disk, 0);
    assert!((1..1 << 20).contains(&leaf("esparso").size.disk));
    assert_eq!(leaf("so buracos").size.disk, 0);
    // O fluxo extra não entra: a lista só descreve o conteúdo principal.
    assert_eq!(leaf("fluxo").size, leaf("comum").size);
}

#[test]
fn cloud_files_are_marked_and_never_opened() {
    let (_root, dir) = root();
    fs::write(dir.join("nuvem"), "x").unwrap();
    // O Windows deixa marcar um arquivo comum como fora do ar.
    run("attrib", &["+O"], &dir.join("nuvem"));
    let leaf = native(&dir)[&b"nuvem"[..]].unwrap();
    assert!(leaf.attributes.online_only);
}

#[test]
fn every_name_of_a_file_has_the_same_identity() {
    let (_root, dir) = root();
    fs::write(dir.join("a"), "x").unwrap();
    fs::write(dir.join("c"), "x").unwrap();
    fs::hard_link(dir.join("a"), dir.join("b")).unwrap();
    let found = native(&dir);
    let links = |name: &str| found[name.as_bytes()].unwrap().links;
    assert!(matches!(links("a"), Links::Unsure(_)));
    assert_eq!(links("a"), links("b"));
    assert_ne!(links("a"), links("c"));
}

#[test]
fn opening_a_missing_folder_fails() {
    let (_root, dir) = root();
    let reader = NativeReader::new(&dir).unwrap();
    let mut buffer = ListBuffer::default();
    let result = reader.read(&dir.join("nada"), &mut buffer, &mut |_| panic!());
    assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::NotFound);
    assert!(NativeReader::new(&dir.join("nada")).is_none());
}

/// O que `report` diz de um item que a lista descreve assim. `None` é uma
/// pasta em que a varredura entra.
fn reported(attributes: u32, reparse_tag: u32, id: u128) -> Option<Leaf> {
    let entry = Entry {
        attributes,
        reparse_tag,
        id,
        allocated: 0,
        logical: 9,
        modified: None,
        name: b"x\0",
    };
    let mut seen = None;
    // Se o arquivo fosse aberto, a falta dele apareceria como problema.
    let reader = NativeReader {
        identity: u128::MAX,
    };
    _ = reader.report(Path::new(r"C:\nao existe"), &entry, b"x", &mut |found| {
        seen = Some(match found {
            Found::Dir { .. } => None,
            Found::Leaf { leaf, .. } => Some(leaf),
            Found::Problem { .. } => panic!("{found:?}"),
        });
        ControlFlow::Continue(())
    });
    seen.unwrap()
}

#[test]
fn only_reparse_points_to_other_places_are_links() {
    const CLOUD: u32 = 0x9000_001A;
    const SYMLINK: u32 = 0xA000_000C;
    const JUNCTION: u32 = 0xA000_0003;
    let (dir, reparse, offline) = (0x10, 0x400, 0x1000);
    // As pastas do OneDrive são pontos de reanálise, mas o conteúdo é delas.
    assert!(reported(dir | reparse, CLOUD, 1).is_none());
    assert!(reported(dir, 0, 1).is_none());
    let kind = |attributes, tag| reported(attributes, tag, 1).unwrap().kind;
    assert_eq!(kind(dir | reparse, JUNCTION), LeafKind::Link);
    assert_eq!(kind(dir | reparse, SYMLINK), LeafKind::Link);
    assert_eq!(kind(reparse, SYMLINK), LeafKind::Link);
    assert_eq!(kind(reparse | offline, CLOUD), LeafKind::File);
}

#[test]
fn every_cloud_mark_prevents_opening() {
    for mark in [0x1000, 0x4_0000, 0x40_0000] {
        let leaf = reported(mark, 0, 1).unwrap();
        assert!(leaf.attributes.online_only);
        assert_eq!(leaf.size.disk, 0);
    }
}

#[test]
fn the_whole_identity_is_kept() {
    // O ReFS usa os 128 bits.
    for id in [1, 1 << 40, 1 << 127 | 5] {
        let links = reported(0x1000, 0, id).unwrap().links;
        assert_eq!(links, Links::Unsure(hectare_core::FileKey(id)));
    }
}
