use super::FileKind;
use crate::{Batch, ByteSize, Item, Tree, TreeBuilder};

/// Tipo do único item de uma pasta.
fn kind_of(name: &str, item: impl FnOnce(&TreeBuilder) -> Item) -> FileKind {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let mut batch = Batch::new(builder.root_dir());
    batch.push(name.as_bytes(), item(&builder)).unwrap();
    builder.add(&batch).unwrap();
    let tree: Tree = builder.finish().unwrap();
    FileKind::of(&tree.children(tree.root().id()).next().unwrap())
}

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
        let size = ByteSize::new(1);
        let kind = kind_of(name, |_| Item::file(size, size));
        assert_eq!(kind, expected, "{name}");
    }
}

#[test]
fn folder_name_is_not_a_file_type() {
    let kind = kind_of("fotos.jpg", |builder| {
        Item::dir(builder.dir_ids().next().unwrap())
    });
    assert_eq!(kind, FileKind::Other);
}

#[test]
fn legend_order_matches_the_number_of_each_kind() {
    for (index, kind) in FileKind::ALL.into_iter().enumerate() {
        assert_eq!(kind as usize, index);
    }
}
