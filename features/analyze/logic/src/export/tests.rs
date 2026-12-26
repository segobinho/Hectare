use super::{Export, Table, temporary};
use crate::{Cancel, Hit, largest};
use hectare_core::{Batch, ByteSize, Item, Timestamp, Tree, TreeBuilder};
use hectare_testkit::nested::{self, Nested, dir, file};
use jiff::tz::{TimeZone, offset};
use serde_json::Value;
use std::{fs, io};

fn table(separator: char) -> Table {
    Table {
        separator,
        titles: ["Nome", "Pasta", "Bytes", "Modificado", "Tipo"].map(str::to_owned),
        kinds: [
            "Vídeo",
            "Imagem",
            "Áudio",
            "Documento",
            "Compactado",
            "Programa",
            "Código",
            "Outros",
        ]
        .map(str::to_owned),
    }
}

fn hits(tree: &Tree) -> Vec<Hit> {
    largest(tree, usize::MAX, &Cancel::default()).unwrap().hits
}

fn csv(tree: &Tree, separator: char) -> String {
    let (hits, mut output) = (hits(tree), Vec::new());
    let zone = TimeZone::fixed(offset(-3));
    let export = Export { tree, hits: &hits };
    export
        .write_csv(&mut output, &table(separator), &zone)
        .unwrap();
    String::from_utf8(output).unwrap()
}

fn json(tree: &Tree) -> Value {
    let (hits, mut output) = (hits(tree), Vec::new());
    let export = Export { tree, hits: &hits };
    export.write_json(&mut output).unwrap();
    serde_json::from_slice(&output).unwrap()
}

/// Pasta `names`, como o sistema a escreve.
fn folder(names: &[&str]) -> String {
    let separator = if cfg!(windows) { "\\" } else { "/" };
    let tree = nested::tree(&[]).unwrap();
    let root = tree
        .path(tree.root().id(), separator.as_bytes()[0])
        .unwrap();
    let root = String::from_utf8(root).unwrap();
    names.iter().fold(root, |path, name| {
        let gap = if path.ends_with(separator) {
            ""
        } else {
            separator
        };
        format!("{path}{gap}{name}")
    })
}

#[test]
fn csv_has_a_line_per_file() {
    let photo = Nested::File {
        name: "praia.jpg".to_owned(),
        size: 2_048,
        modified: 1_700_000_000,
    };
    let tree = nested::tree(&[dir("Férias", vec![photo]), file("LEIAME", 5)]).unwrap();
    let expected = format!(
        "\u{FEFF}Nome;Pasta;Bytes;Modificado;Tipo\r\n\
         praia.jpg;{};2048;2023-11-14 19:13:20;Imagem\r\n\
         LEIAME;{};5;;Outros\r\n",
        folder(&["Férias"]),
        folder(&[]),
    );
    assert_eq!(csv(&tree, ';'), expected);
}

#[test]
fn csv_protects_what_would_break_the_table() {
    let cases = [
        ("a;b.txt", "\"a;b.txt\""),
        ("a,b.txt", "a,b.txt"),
        ("a\"b.txt", "\"a\"\"b.txt\""),
        ("a\nb.txt", "\"a\nb.txt\""),
        ("=1+1.txt", "'=1+1.txt"),
        ("+a.txt", "'+a.txt"),
        ("-a.txt", "'-a.txt"),
        ("@a.txt", "'@a.txt"),
        ("=a;b.txt", "\"'=a;b.txt\""),
    ];
    for (name, cell) in cases {
        let tree = nested::tree(&[file(name, 1)]).unwrap();
        let text = csv(&tree, ';');
        let (_, line) = text.split_once("\r\n").unwrap();
        assert!(line.starts_with(&format!("{cell};")), "{name:?}: {line:?}");
    }
    let tree = nested::tree(&[file("a,b.txt", 1)]).unwrap();
    assert!(csv(&tree, ',').contains("\"a,b.txt\","));
}

#[test]
fn json_describes_each_file() {
    let tree = nested::tree(&[dir("a", vec![file("x.mp4", 9)]), file("y", 3)]).unwrap();
    let report = json(&tree);
    assert_eq!(report["format"], 1);
    let files = report["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    let expected = serde_json::json!({
        "name": "x.mp4",
        "folder": folder(&["a"]),
        "disk_bytes": 9,
        "logical_bytes": 9,
        "modified": null,
        "kind": "video",
        "shared": false,
    });
    assert_eq!(files[0], expected);
    assert_eq!(files[1]["kind"], "other");
    let empty = json(&nested::tree(&[]).unwrap());
    assert_eq!(empty["files"], serde_json::json!([]));
}

#[test]
fn json_keeps_the_bytes_of_a_name_that_is_not_text() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let mut batch = Batch::new(builder.root_dir());
    let size = ByteSize::new(1);
    let item = Item::file(size, size).with_modified(Timestamp::from_unix(7));
    batch.push(b"a\xFF", item).unwrap();
    builder.add(&batch).unwrap();
    let file = &json(&builder.finish().unwrap())["files"][0];
    assert_eq!(file["name"], "a\u{FFFD}");
    assert_eq!(file["name_bytes"], serde_json::json!([97, 255]));
    assert_eq!(file["modified"], 7);
}

#[test]
fn saving_replaces_the_file_only_when_it_works() {
    let place = tempfile::tempdir().unwrap();
    let path = place.path().join("lista.json");
    let tree = nested::tree(&[file("a", 1)]).unwrap();
    let hits = hits(&tree);
    let export = Export {
        tree: &tree,
        hits: &hits,
    };
    fs::write(&path, "antigo").unwrap();
    let failed = export.save(&path, |_, _| Err(io::Error::other("disco cheio")));
    assert_eq!(failed.unwrap_err().to_string(), "disco cheio");
    assert_eq!(fs::read_to_string(&path).unwrap(), "antigo");

    export
        .save(&path, |export, output| export.write_json(output))
        .unwrap();
    assert!(fs::read_to_string(&path).unwrap().contains("\"files\""));
    // Nada fica para trás.
    assert_eq!(fs::read_dir(place.path()).unwrap().count(), 1);
}

#[test]
fn saving_never_touches_a_neighbour() {
    let place = tempfile::tempdir().unwrap();
    let path = place.path().join("lista.csv");
    let neighbour = temporary(&path);
    fs::write(&neighbour, "da pessoa").unwrap();
    let tree = nested::tree(&[]).unwrap();
    let export = Export {
        tree: &tree,
        hits: &[],
    };
    let error = export.save(&path, |_, _| Ok(())).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read_to_string(&neighbour).unwrap(), "da pessoa");
    assert!(!path.exists());
}
