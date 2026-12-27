use super::{CleanupList, Listed};
use hectare_core::ItemPath;

fn path(path: &str) -> ItemPath {
    path.split('/').fold(ItemPath::root(), |folder, name| {
        folder.child(name.as_bytes())
    })
}

fn list(items: &[&str]) -> CleanupList {
    let mut list = CleanupList::default();
    for item in items {
        list.add(path(item));
    }
    list
}

#[test]
fn a_folder_takes_the_place_of_what_is_inside() {
    // `a-b` e `a b` ficam perto de `a` em ordem de texto, mas não dentro dela.
    let mut list = list(&["a/1", "a/b/2", "a-b", "a b", "a/3"]);
    assert_eq!(list.len(), 5);
    list.add(path("a"));
    let left: Vec<_> = list.iter().map(|(item, _)| item.clone()).collect();
    assert_eq!(left, [path("a"), path("a b"), path("a-b")]);
    // O que está dentro já vai junto.
    list.add(path("a/b"));
    assert_eq!(list.len(), 3);
    assert_eq!(list.status(&path("a")), Listed::Yes);
    assert_eq!(list.status(&path("a/b/2")), Listed::Inside);
    assert_eq!(list.status(&path("c")), Listed::No);
}

#[test]
fn unchecking_keeps_the_item() {
    let mut list = list(&["a", "b"]);
    assert!(list.check(&path("a"), false));
    assert!(!list.check(&path("a"), false));
    assert!(!list.check(&path("nada"), false));
    let checked: Vec<_> = list.iter().map(|(_, checked)| checked).collect();
    assert_eq!(checked, [false, true]);
    assert!(list.remove(&path("a")));
    assert!(!list.remove(&path("a")));
}
