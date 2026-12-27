use super::{difference, is_windows_path, lower, put, restore, take, usual_disk};
use crate::{Details, Info, VolumeInfo};
use hectare_core::Timestamp;
use hectare_testkit::nested;
use proptest::prelude::*;
use std::path::Path;

proptest! {
    #[test]
    fn numbers_come_back(value: u64, base: u64) {
        let mut stored = Vec::new();
        put(&mut stored, value);
        let mut input = &stored[..];
        prop_assert_eq!(take(&mut input), Some(value));
        prop_assert!(input.is_empty());
        prop_assert_eq!(restore(difference(value, base), base), value);
    }
}

#[test]
fn numbers_that_do_not_fit_are_refused() {
    let mut largest = vec![0xFF; 9];
    largest.push(1);
    assert_eq!(take(&mut &largest[..]), Some(u64::MAX));
    largest[9] = 2;
    assert_eq!(take(&mut &largest[..]), None);
    assert_eq!(take(&mut &[0x80; 11][..]), None);
    assert_eq!(take(&mut &[0x80][..]), None);
    assert_eq!(take(&mut &[][..]), None);
}

#[test]
fn small_differences_use_one_byte() {
    for (value, base) in [(10, 12), (12, 10), (0, 0)] {
        assert!(difference(value, base) < 0x80);
    }
    assert_eq!(usual_disk(1), 4096);
    assert_eq!(usual_disk(4096), 4096);
    assert_eq!(usual_disk(0), 0);
}

#[test]
fn knows_where_case_does_not_matter() {
    assert!(is_windows_path(b"C:\\"));
    assert!(is_windows_path(b"\\\\servidor\\pasta"));
    assert!(!is_windows_path(b"/home"));
    assert_eq!(lower("AÇÃO".as_bytes()), "ação".as_bytes());
    assert_eq!(lower(b"A\xFFB"), b"a\xFFb");
}

#[test]
fn the_path_goes_back_to_the_system() {
    let details = Details {
        taken: Timestamp::from_unix(5).unwrap(),
        volume: VolumeInfo::default(),
    };
    let tree = nested::tree_at("/dados/Fotos de verão".as_bytes(), &[]).unwrap();
    let info = Info::of(&tree, details);
    assert_eq!(info.path(), Path::new("/dados/Fotos de verão"));
}
