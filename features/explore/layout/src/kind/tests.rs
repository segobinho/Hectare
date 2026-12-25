use super::FileKind;
use hectare_testkit::nested::{self, dir, file};

#[test]
fn reads_the_extension_in_any_case() {
    let cases = [
        ("FILME.MP4", FileKind::Video),
        ("foto.JPeG", FileKind::Image),
        ("faixa.flac", FileKind::Audio),
        ("contrato.final.pdf", FileKind::Document),
        ("backup.tar.gz", FileKind::Archive),
        ("setup.exe", FileKind::Program),
        ("main.rs", FileKind::Code),
        ("dados.xyz", FileKind::Other),
        ("LEIAME", FileKind::Other),
        (".mp4", FileKind::Other),
    ];
    for (name, expected) in cases {
        let tree = nested::tree(&[file(name, 1)]).unwrap();
        let entry = tree.children(tree.root().id()).next().unwrap();
        assert_eq!(FileKind::of(&entry), expected, "{name}");
    }
}

#[test]
fn folder_name_is_not_a_file_type() {
    let tree = nested::tree(&[dir("fotos.jpg", vec![])]).unwrap();
    let entry = tree.children(tree.root().id()).next().unwrap();
    assert_eq!(FileKind::of(&entry), FileKind::Other);
}

#[test]
fn legend_order_matches_the_number_of_each_kind() {
    for (index, kind) in FileKind::ALL.into_iter().enumerate() {
        assert_eq!(kind as usize, index);
    }
}
