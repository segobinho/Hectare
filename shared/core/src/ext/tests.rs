use super::{ExtId, ExtTable, Extension};

fn extension(name: &str) -> Option<Vec<u8>> {
    let mut table = ExtTable::default();
    let id = table.intern(name.as_bytes());
    match table.get(id) {
        Extension::Known(text) => Some(text.to_vec()),
        Extension::None | Extension::Other => None,
    }
}

#[test]
fn takes_what_follows_the_last_dot() {
    assert_eq!(extension("foto.jpg"), Some(b"jpg".to_vec()));
    assert_eq!(extension("backup.tar.gz"), Some(b"gz".to_vec()));
    assert_eq!(extension("FOTO.JPG"), Some(b"jpg".to_vec()));
}

#[test]
fn some_names_have_no_extension() {
    for name in ["leia-me", ".gitignore", "fim.", "a.12345678901234567"] {
        assert_eq!(extension(name), None, "{name}");
    }
    assert_eq!(extension("a.1234567890123456").unwrap().len(), 16);
}

#[test]
fn repeated_extensions_share_the_position() {
    let mut table = ExtTable::default();
    assert_eq!(table.intern(b"a.txt"), table.intern(b"b.TXT"));
    assert_ne!(table.intern(b"a.txt"), table.intern(b"a.tx"));
}

#[test]
fn a_full_table_groups_the_rest_as_other() {
    let mut table = ExtTable::default();
    let capacity = usize::from(u16::MAX) + 1 - ExtId::FIRST;
    for number in 0..capacity {
        let id = table.intern(format!("a.{number}").as_bytes());
        assert!(matches!(table.get(id), Extension::Known(_)));
    }
    let id = table.intern(b"a.nova");
    assert_eq!(table.get(id), Extension::Other);
    // As que já estavam continuam funcionando.
    let id = table.intern(b"a.0");
    assert_eq!(table.get(id), Extension::Known(b"0"));
}
