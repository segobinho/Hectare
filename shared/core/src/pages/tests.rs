use super::{PAGE, Pages};

fn numbers(len: usize) -> Pages<u32> {
    let mut pages = Pages::default();
    for value in 0..len {
        pages.push(value as u32);
    }
    pages
}

#[test]
fn works_like_a_vector_around_the_edges() {
    for len in [0, 1, PAGE - 1, PAGE, PAGE + 1, 3 * PAGE] {
        let mut pages = numbers(len);
        assert_eq!(pages.len(), len);
        assert!(pages.iter().copied().eq(0..len as u32));
        assert_eq!(pages.get(len), None);
        if let Some(last) = len.checked_sub(1) {
            assert_eq!(pages[last], last as u32);
            pages[last] = 7;
            assert_eq!(pages.get(last), Some(&7));
        }
    }
}

#[test]
fn growing_fills_with_the_value_and_never_shrinks() {
    let mut pages = numbers(3);
    pages.grow(PAGE + 2, 9);
    assert_eq!(pages.len(), PAGE + 2);
    assert_eq!((pages[2], pages[3], pages[PAGE + 1]), (2, 9, 9));
    pages.grow(1, 0);
    assert_eq!(pages.len(), PAGE + 2);
}

#[test]
fn reserves_at_most_one_page_too_much() {
    assert!(numbers(10).memory() < 200);
    let mut pages = numbers(2 * PAGE + 1);
    assert!(pages.memory() < 3 * PAGE * 4 + 200);
    pages.shrink();
    assert!(pages.memory() < 2 * PAGE * 4 + 200);
}
