use super::{MAX_NAME, NameArena, NamePages, PAGE};
use crate::TreeError;
use proptest::prelude::*;

/// Guarda os nomes em um lote e copia todos para `pages`.
fn copy_all(pages: &mut NamePages, names: &[Vec<u8>]) -> Vec<u32> {
    let mut batch = NameArena::default();
    let positions: Vec<_> = names.iter().map(|name| batch.push(name).unwrap()).collect();
    pages.check_room(&batch, u32::MAX).unwrap();
    let copy = |position| pages.copy(&batch, position);
    positions.into_iter().map(copy).collect()
}

#[test]
fn short_names_cost_one_extra_byte() {
    let mut names = NameArena::default();
    names.push(&[b'a'; 127]).unwrap();
    assert_eq!(names.push(&[b'b'; 128]), Ok(128));
    assert_eq!(names.push(b"c"), Ok(128 + 130));
}

#[test]
fn keeps_the_longest_name_and_rejects_a_longer_one() {
    let mut pages = NamePages::default();
    let longest = vec![b'x'; MAX_NAME];
    let position = copy_all(&mut pages, std::slice::from_ref(&longest))[0];
    assert_eq!(pages.get(position), longest);
    let error = NameArena::default().push(&vec![b'x'; MAX_NAME + 1]);
    assert_eq!(error, Err(TreeError::NameTooLong(MAX_NAME + 1)));
}

#[test]
fn respects_the_limit() {
    let mut pages = NamePages::default();
    copy_all(&mut pages, &[b"abc".to_vec()]);
    let mut batch = NameArena::default();
    batch.push(b"de").unwrap();
    assert_eq!(pages.check_room(&batch, 7), Ok(()));
    let error = Err(TreeError::TooManyNameBytes);
    assert_eq!(pages.check_room(&batch, 6), error);
}

#[test]
fn names_never_split_between_pages() {
    let mut pages = NamePages::default();
    let names: Vec<_> = (0..5)
        .map(|n| vec![n; PAGE / 2 - 10 * n as usize])
        .collect();
    let names: Vec<_> = names
        .into_iter()
        .map(|mut name| {
            name.truncate(MAX_NAME);
            name
        })
        .collect();
    // Um por vez, para que o limite seja conferido a cada passagem de bloco.
    for name in &names {
        let mut batch = NameArena::default();
        let from = batch.push(name).unwrap();
        let limit = pages.end() + batch.len();
        let fits_here = pages.end() % PAGE + batch.len() <= PAGE;
        assert_eq!(pages.check_room(&batch, limit as u32).is_ok(), fits_here);
        let position = pages.copy(&batch, from);
        assert_eq!(pages.get(position), &name[..]);
    }
    assert!(pages.pages.len() > 2);
    assert!(pages.pages.iter().all(|page| page.len() <= PAGE));
}

proptest! {
    #[test]
    fn returns_the_same_bytes(
        first in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..300), 0..20),
        second in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..300), 0..20),
    ) {
        let mut pages = NamePages::default();
        let mut positions = copy_all(&mut pages, &first);
        positions.extend(copy_all(&mut pages, &second));
        for (position, name) in positions.into_iter().zip(first.iter().chain(&second)) {
            prop_assert_eq!(pages.get(position), &name[..]);
        }
    }
}
