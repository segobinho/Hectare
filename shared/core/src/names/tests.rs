use super::{MAX_NAME, NameArena};
use crate::TreeError;
use proptest::prelude::*;

#[test]
fn short_names_cost_one_extra_byte() {
    let mut names = NameArena::default();
    names.push(&[b'a'; 127]).unwrap();
    assert_eq!(names.push(&[b'b'; 128]), Ok(128));
    assert_eq!(names.push(b"c"), Ok(128 + 130));
}

#[test]
fn keeps_the_longest_name_and_rejects_a_longer_one() {
    let mut names = NameArena::default();
    let longest = vec![b'x'; MAX_NAME];
    let position = names.push(&longest).unwrap();
    assert_eq!(names.get(position), longest);
    let error = names.push(&vec![b'x'; MAX_NAME + 1]);
    assert_eq!(error, Err(TreeError::NameTooLong(MAX_NAME + 1)));
}

#[test]
fn respects_the_limit_when_joining() {
    let (mut names, mut other) = (NameArena::default(), NameArena::default());
    names.push(b"abc").unwrap();
    other.push(b"de").unwrap();
    assert_eq!(names.offset_for(&other, 7), Ok(4));
    assert_eq!(
        names.offset_for(&other, 6),
        Err(TreeError::TooManyNameBytes)
    );
}

proptest! {
    #[test]
    fn returns_the_same_bytes(
        first in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..300), 0..20),
        second in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..300), 0..20),
    ) {
        let (mut names, mut other) = (NameArena::default(), NameArena::default());
        let mut positions: Vec<_> = first.iter().map(|name| names.push(name).unwrap()).collect();
        let added: Vec<_> = second.iter().map(|name| other.push(name).unwrap()).collect();
        let offset = names.offset_for(&other, u32::MAX).unwrap();
        names.append(&other);
        positions.extend(added.into_iter().map(|position| offset + position));
        for (position, name) in positions.into_iter().zip(first.iter().chain(&second)) {
            prop_assert_eq!(names.get(position), &name[..]);
        }
    }
}
