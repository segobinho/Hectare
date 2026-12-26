use super::{printable, progress_line};
use hectare_core::ByteSize;
use hectare_scan::Progress;

#[test]
fn control_characters_never_reach_the_terminal() {
    assert_eq!(printable("a\x1b[31m\nb"), "a\\u{1b}[31m\\nb");
    assert_eq!(printable("ação 🦀"), "ação 🦀");
}

#[test]
fn progress_shows_the_end_of_a_long_path() {
    let progress = Progress {
        items: 12,
        disk: ByteSize::new(1536),
        issues: 0,
        current: Some(format!("{}/fim", "é".repeat(100)).into()),
        engine: None,
    };
    let line = progress_line(&progress);
    assert!(line.starts_with("12 itens, 1.5 KB  é"), "{line}");
    assert!(line.ends_with("é/fim"));
    assert_eq!(line.chars().filter(|&letter| letter == 'é').count(), 36);
}
