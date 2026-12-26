use super::{Color, InvalidColor};

fn color(text: &str) -> Color {
    text.parse().unwrap()
}

#[test]
fn reads_only_six_hexadecimal_digits() {
    assert_eq!(color("#0E3a42"), Color::new(0x0E, 0x3A, 0x42));
    for wrong in [
        "0E3A42", "#0E3A4", "#0E3A422", "#0E3A4G", "#+E3A42", "", "#ééé",
    ] {
        assert_eq!(wrong.parse::<Color>(), Err(InvalidColor), "{wrong}");
    }
}

#[test]
fn mixing_goes_from_one_color_to_the_other() {
    let (black, white) = (color("#000000"), color("#FFFFFF"));
    assert_eq!(black.mix(white, 0.), black);
    assert_eq!(black.mix(white, 1.), white);
    assert_eq!(black.mix(white, 0.2), color("#333333"));
}

#[test]
fn contrast_matches_the_accessibility_rules() {
    let (black, white) = (color("#000000"), color("#FFFFFF"));
    assert!((black.contrast(white) - 21.).abs() < 0.01);
    assert!((white.contrast(white) - 1.).abs() < 0.01);
    // Exemplo conhecido: o cinza mais claro aceito para texto em branco.
    assert!((color("#767676").contrast(white) - 4.54).abs() < 0.01);
}

#[test]
fn ink_is_the_most_readable_text_color() {
    assert_eq!(color("#F2C14E").ink(), Color::INK);
    assert_eq!(color("#0E3A42").ink(), Color::WHITE);
}
