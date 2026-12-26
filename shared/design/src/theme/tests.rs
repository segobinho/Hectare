use super::{Mode, Theme, ThemeError, ThemeProblem};
use crate::color::Color;

const SMALL: &str = r##"{
  "name": "Teste",
  "font": "Figtree",
  "radius": 3,
  "spacing": 1.0,
  "dark": {
    "bar": "#0E3A42",
    "background": "#0B2227",
    "text": "#EAF4F4",
    "accent": "#F2C14E"
  }
}"##;

fn color(text: &str) -> Color {
    text.parse().unwrap()
}

/// Troca um trecho do arquivo válido e devolve o erro.
#[track_caller]
fn error(from: &str, to: &str) -> ThemeError {
    assert!(SMALL.contains(from), "{from}");
    Theme::parse(&SMALL.replacen(from, to, 1)).unwrap_err()
}

#[test]
fn computes_what_the_file_leaves_out() {
    let theme = Theme::parse(SMALL).unwrap();
    let palette = theme.palette(Mode::Dark);
    let (background, text) = (color("#0B2227"), color("#EAF4F4"));
    assert_eq!(palette.panel, background.mix(text, 0.04));
    assert_eq!(palette.selection, color("#F2C14E"));
    assert_eq!(palette.selection_text, Color::INK);
    assert_eq!(palette.danger, color("#FF9C8F"));
}

#[test]
fn a_theme_with_one_mode_uses_it_for_both() {
    let theme = Theme::parse(SMALL).unwrap();
    assert_eq!(theme.palette(Mode::Light), theme.palette(Mode::Dark));
}

#[test]
fn the_file_can_adjust_any_color() {
    let adjusted = SMALL.replace("\"bar\"", "\"panel\": \"#123456\", \"bar\"");
    let theme = Theme::parse(&adjusted).unwrap();
    assert_eq!(theme.palette(Mode::Dark).panel, color("#123456"));
}

#[test]
fn points_to_the_line_of_each_problem() {
    use ThemeProblem as P;
    for (from, to, line, problem) in [
        ("\"#EAF4F4\"", "\"#EAF4F4", 9, P::OpenQuote),
        ("\"radius\": 3,", "\"radius\": 3", 5, P::Comma),
        ("\"#F2C14E\"", "\"#F2C14E\",", 11, P::Comma),
        ("\"text\"", "\"texto\"", 9, P::UnknownField("texto".into())),
        ("#EAF4F4", "azul", 9, P::InvalidColor("azul".into())),
        ("\"radius\": 3", "\"radius\": \"3\"", 4, P::WrongValue),
        ("\"dark\":", "\"dark\"", 6, P::Syntax),
    ] {
        let expected = ThemeError {
            line: Some(line),
            problem,
        };
        assert_eq!(error(from, to), expected, "{to}");
    }
}

#[test]
fn says_which_field_is_missing() {
    let missing = error("    \"text\": \"#EAF4F4\",\n", "");
    assert_eq!(missing.problem, ThemeProblem::MissingField("text".into()));
    let empty = error("\"dark\"", "\"name_en\": \"x\", \"nada\"");
    assert_eq!(empty.problem, ThemeProblem::UnknownField("nada".into()));
    assert_eq!(Theme::parse("").unwrap_err().problem, ThemeProblem::Syntax);
}

#[test]
fn refuses_sizes_that_would_break_the_screen() {
    let radius = error("\"radius\": 3", "\"radius\": 90");
    assert_eq!(radius.problem, ThemeProblem::OutOfRange("radius"));
    let spacing = error("\"spacing\": 1.0", "\"spacing\": 0.1");
    assert_eq!(spacing.problem, ThemeProblem::OutOfRange("spacing"));
}
