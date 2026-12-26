use super::Folder;

fn fold(name: &str) -> String {
    Folder::default().fold(name.as_bytes()).to_owned()
}

#[test]
fn case_and_accents_do_not_matter() {
    let cases = [
        ("Relatório.PDF", "relatorio.pdf"),
        ("AÇÃO", "acao"),
        ("São João", "sao joao"),
        ("Zürich", "zurich"),
        ("ÑANDÚ", "nandu"),
        ("Việt Nam", "viet nam"),
        ("İstanbul", "istanbul"),
        ("ΟΔΟΣ οδός", "οδοσ οδοσ"),
        ("Отчёт", "отчет"),
        ("写真", "写真"),
    ];
    for (name, expected) in cases {
        assert_eq!(fold(name), expected);
    }
}

#[test]
fn composed_and_separate_accents_are_equal() {
    assert_eq!(fold("a\u{301}c\u{327}a\u{303}o"), fold("áção"));
}

#[test]
fn a_name_that_is_not_text_keeps_the_readable_part() {
    let mut folder = Folder::default();
    assert_eq!(folder.fold(b"F\xFFoto"), "f\u{FFFD}oto");
    // Nada sobra do nome anterior.
    assert_eq!(folder.fold(b"B"), "b");
}
