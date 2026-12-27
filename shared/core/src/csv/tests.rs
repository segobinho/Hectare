use super::write_csv_cell;

fn cell(text: &str) -> String {
    let mut output = Vec::new();
    write_csv_cell(&mut output, text, ';').unwrap();
    String::from_utf8(output).unwrap()
}

#[test]
fn quotes_only_what_needs_quotes() {
    assert_eq!(cell("foto.jpg"), "foto.jpg");
    assert_eq!(cell("a,b"), "a,b");
    assert_eq!(cell("a;b"), "\"a;b\"");
    assert_eq!(cell("a\"b"), "\"a\"\"b\"");
    assert_eq!(cell("a\nb"), "\"a\nb\"");
}

#[test]
fn a_name_never_becomes_a_formula() {
    for text in ["=1+1", "+1", "-1", "@a", "\ta"] {
        assert_eq!(cell(text), format!("'{text}"));
    }
}
