use super::{Code, check_texts};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

fn problems(code: &str) -> Vec<String> {
    let code = Code::parse(code);
    let found = code.loose_values().into_iter().chain(code.loose_texts());
    found
        .map(|(line, problem)| format!("{line}: {problem}"))
        .collect()
}

fn texts(value: Value) -> Map<String, Value> {
    value.as_object().unwrap().clone()
}

#[test]
fn finds_measures_and_colors_outside_the_theme() {
    let code = r##"
        div().w(px(12.)).gap_2()
        .text_sm().bg(rgb(0xffffff))
        .font_family("Arial")
        color("#A0B1C2")
    "##;
    assert_eq!(
        problems(code),
        [
            "2: valor solto: px(",
            "2: valor solto: .gap_2()",
            "3: valor solto: rgb(",
            "3: valor solto: .text_sm()",
            "4: valor solto: font_family(",
            "5: cor solta: #A0B1C2",
        ]
    );
}

#[test]
fn accepts_what_comes_from_the_theme() {
    let code = r##"
        div().px(design.space(Space::Small)).min_w_0().size_full().border_b_1()
        // div().w(px(12.)) e "uma frase qualquer"
        .id("read-disk").font_family(design.font.clone())
        #[expect(x, reason = "uma frase qualquer")]
        KeyBinding::new("enter", Enter, Some("FileTable > DataTable"))
    "##;
    assert!(problems(code).is_empty(), "{:?}", problems(code));
}

#[test]
fn finds_phrases_written_in_the_code() {
    assert_eq!(
        problems("label(\"Ler disco\")\nlabel(\"Início\")"),
        [
            "1: texto sem tradução: \"Ler disco\"",
            "2: texto sem tradução: \"Início\"",
        ]
    );
}

#[test]
fn every_text_exists_in_both_languages_and_is_used() {
    let texts = texts(json!({
        "ok": { "pt-BR": "%{count} itens", "en": "%{count} items" },
        "half": { "pt-BR": "Só aqui" },
        "slots": { "pt-BR": "%{name}", "en": "%{nome}" },
        "old": { "pt-BR": "Antigo", "en": "Old" },
    }));
    let code = Code::parse(
        "t!(\"ok\", count = 1) t!(\n  \"half\") t!(\"slots\") t!(\"new\") format!(\"x\")",
    );
    let used: BTreeSet<_> = code.keys().into_iter().collect();
    assert_eq!(
        check_texts(&texts, &used),
        [
            "o texto \"half\" não existe em en",
            "o texto \"new\" não existe",
            "o texto \"old\" não é usado",
            "o texto \"slots\" recebe valores diferentes",
        ]
    );
}
