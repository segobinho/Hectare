use super::{decode, encode};
use std::{ffi::OsString, os::windows::ffi::OsStringExt};

fn check(units: &[u16]) {
    let mut bytes = vec![1, 2, 3];
    encode(units.iter().copied(), &mut bytes);
    let expected = OsString::from_wide(units);
    assert_eq!(bytes, expected.as_encoded_bytes(), "{units:X?}");
    assert_eq!(decode(&bytes), units);
}

#[test]
fn matches_the_standard_library() {
    for text in ["", "a.txt", "ação", "日本", "🦀 x 🦀"] {
        check(&text.encode_utf16().collect::<Vec<_>>());
    }
    // Todas as sequências de até quatro unidades com metades de pares.
    let units = [0x61, 0xE9, 0xD7FF, 0xD800, 0xDBFF, 0xDC00, 0xDFFF, 0xE000];
    let mut names: Vec<Vec<u16>> = vec![vec![]];
    for _ in 0..4 {
        names = names
            .iter()
            .flat_map(|name| units.map(|unit| [name.as_slice(), &[unit]].concat()))
            .collect();
        names.iter().for_each(|name| check(name));
    }
}
