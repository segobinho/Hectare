use super::{Export, Table};
use crate::{Case, Comparison};
use hectare_testkit::nested::{self, dir, file};
use serde_json::Value;
use std::sync::{Arc, atomic::AtomicBool};

fn comparison() -> Comparison {
    let before = nested::tree(&[
        dir("a;b", vec![file("sumiu", 10), file("=1+1", 5)]),
        file("igual", 3),
    ]);
    let after = nested::tree(&[
        dir("a;b", vec![file("=1+1", 2)]),
        file("igual", 3),
        file("novo", 7),
    ]);
    let (before, after) = (Arc::new(before.unwrap()), Arc::new(after.unwrap()));
    Comparison::new(before, after, Case::Matters, &AtomicBool::new(false)).unwrap()
}

#[test]
fn a_spreadsheet_gets_numbers_with_sign() {
    let comparison = comparison();
    let table = Table {
        separator: ';',
        titles: [
            "Nome",
            "Pasta",
            "O que houve",
            "Antes",
            "Agora",
            "Diferença",
        ]
        .map(String::from),
        changes: ["Novo", "Cresceu", "Diminuiu", "Sumiu", "Igual", "?"].map(String::from),
    };
    let mut output = Vec::new();
    let export = Export {
        comparison: &comparison,
        rows: comparison.files(),
    };
    export.write_csv(&mut output, &table).unwrap();
    let text = String::from_utf8(output).unwrap();
    let lines: Vec<_> = text.trim_start_matches('\u{FEFF}').split("\r\n").collect();
    assert_eq!(lines[0], "Nome;Pasta;O que houve;Antes;Agora;Diferença");
    assert!(lines[1].starts_with("sumiu;\"") && lines[1].ends_with(";Sumiu;10;0;-10"));
    assert!(lines[2].starts_with("novo;") && lines[2].ends_with(";Novo;0;7;7"));
    assert!(lines[3].starts_with("'=1+1;") && lines[3].ends_with(";Diminuiu;5;2;-3"));
    assert_eq!(lines.len(), 5);
}

#[test]
fn another_program_gets_the_same_list() {
    let comparison = comparison();
    let mut output = Vec::new();
    let export = Export {
        comparison: &comparison,
        rows: comparison.files(),
    };
    export.write_json(&mut output).unwrap();
    let json: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(json["format"], 1);
    let items = json["items"].as_array().unwrap();
    let short: Vec<_> = items
        .iter()
        .map(|item| {
            (
                item["change"].as_str().unwrap(),
                item["difference_bytes"].as_i64(),
            )
        })
        .collect();
    assert_eq!(
        short,
        [("gone", Some(-10)), ("new", Some(7)), ("shrank", Some(-3))]
    );
    assert_eq!(items[0]["before_bytes"], 10);
}
