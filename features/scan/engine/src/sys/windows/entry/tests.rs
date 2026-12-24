use super::{Entry, Raw, entries};
use hectare_core::Timestamp;
use hectare_testkit::generator::Random;
use std::mem::offset_of;

/// Um item de lista com o nome `name`. `next` é a distância até o seguinte.
fn raw(name: &str, next: u32) -> Vec<u8> {
    let units: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut bytes = vec![0; offset_of!(Raw, FileName)];
    let mut put = |offset: usize, value: &[u8]| {
        bytes[offset..offset + value.len()].copy_from_slice(value);
    };
    put(offset_of!(Raw, NextEntryOffset), &next.to_le_bytes());
    put(
        offset_of!(Raw, LastWriteTime),
        &116_444_736_070_000_000_i64.to_le_bytes(),
    );
    put(offset_of!(Raw, EndOfFile), &5_i64.to_le_bytes());
    put(offset_of!(Raw, AllocationSize), &4096_i64.to_le_bytes());
    put(offset_of!(Raw, FileAttributes), &0x20_u32.to_le_bytes());
    put(
        offset_of!(Raw, FileNameLength),
        &(units.len() as u32).to_le_bytes(),
    );
    put(offset_of!(Raw, FileId), &(3_u128 << 64 | 9).to_le_bytes());
    bytes.extend(units);
    bytes.resize(bytes.len().next_multiple_of(8), 0);
    bytes
}

fn two() -> Vec<u8> {
    let next = raw("ação", 0).len() as u32;
    [raw("ação", next), raw("bcde", 0)].concat()
}

fn names(list: &[u8]) -> Vec<String> {
    let name = |entry: Entry<'_>| String::from_utf16(&entry.name().collect::<Vec<_>>()).unwrap();
    entries(list).map(|entry| name(entry.unwrap())).collect()
}

#[test]
fn reads_every_field() {
    let list = raw("a", 0);
    let entry = entries(&list).next().unwrap().unwrap();
    assert_eq!((entry.logical, entry.allocated), (5, 4096));
    assert_eq!(entry.modified, Timestamp::from_unix(7));
    assert_eq!((entry.id, entry.attributes), (3 << 64 | 9, 0x20));
    assert_eq!(names(&two()), ["ação", "bcde"]);
}

#[test]
fn recognizes_the_folder_itself_and_the_one_above() {
    for (name, expected) in [(".", true), ("..", true), ("...", false), (".a", false)] {
        let list = raw(name, 0);
        assert_eq!(entries(&list).next().unwrap().unwrap().is_dots(), expected);
    }
}

#[test]
fn a_cut_list_is_an_error() {
    let list = two();
    for len in 0..list.len() {
        let last = entries(&list[..len]).last().unwrap();
        assert!(last.is_err(), "{len} bytes");
    }
}

#[test]
fn impossible_values_are_errors() {
    let fields = [
        (offset_of!(Raw, NextEntryOffset), 1),
        (offset_of!(Raw, NextEntryOffset), u32::MAX),
        (offset_of!(Raw, FileNameLength), 0),
        (offset_of!(Raw, FileNameLength), 1),
        (offset_of!(Raw, FileNameLength), u32::MAX),
        (offset_of!(Raw, EndOfFile) + 4, u32::MAX),
        (offset_of!(Raw, AllocationSize) + 4, u32::MAX),
    ];
    for (offset, value) in fields {
        let mut list = two();
        list[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        assert!(
            entries(&list).any(|entry| entry.is_err()),
            "{offset} {value}"
        );
    }
}

#[test]
fn a_name_cannot_cover_the_next_item() {
    let mut list = two();
    let next = list.len() / 2;
    let len = next as u32 - offset_of!(Raw, FileName) as u32 + 2;
    let offset = offset_of!(Raw, FileNameLength);
    list[offset..offset + 4].copy_from_slice(&len.to_le_bytes());
    assert!(entries(&list).next().unwrap().is_err());
}

#[test]
fn random_bytes_never_panic_or_loop() {
    let mut random = Random::new(3);
    for _ in 0..200_000 {
        let mut list = two();
        list.truncate(random.below(list.len()) + 1);
        for _ in 0..random.below(6) {
            let at = random.below(list.len());
            list[at] = random.below(256) as u8;
        }
        assert!(entries(&list).count() <= 3);
    }
}
