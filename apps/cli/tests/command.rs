//! Usa o comando como uma pessoa usaria.

#![allow(
    clippy::unwrap_used,
    reason = "o Clippy só reconhece como teste as funções com `#[test]`"
)]

use serde_json::Value;
use std::{fs, path::Path, process::Command};
use tempfile::TempDir;

/// Código de saída, saída normal e saída de erros.
fn hectare(args: &[&str], path: Option<&Path>) -> (i32, String, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_hectare"));
    let output = command.args(args).args(path).output().unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (
        output.status.code().unwrap(),
        text(output.stdout),
        text(output.stderr),
    )
}

fn sample() -> TempDir {
    let root = TempDir::new().unwrap();
    fs::create_dir(root.path().join("grande")).unwrap();
    fs::write(root.path().join("grande/a.bin"), vec![1; 100_000]).unwrap();
    fs::write(root.path().join("medio.txt"), vec![1; 20_000]).unwrap();
    fs::write(root.path().join("pequeno.txt"), "x").unwrap();
    root
}

#[test]
fn text_lists_the_largest_first() {
    let root = sample();
    let (code, output, errors) = hectare(&["scan"], Some(root.path()));
    assert_eq!((code, errors.as_str()), (0, ""));
    let position = |name| output.find(name).unwrap();
    assert!(position("grande") < position("medio.txt"), "{output}");
    assert!(position("medio.txt") < position("pequeno.txt"), "{output}");
    assert!(output.contains("3 arquivos, 1 pastas"), "{output}");
    assert!(!output.contains("estimado"), "{output}");
}

#[test]
fn top_limits_the_list() {
    let root = sample();
    let (_, output, _) = hectare(&["scan", "--top", "1"], Some(root.path()));
    assert!(output.contains("grande") && !output.contains("medio.txt"));
    assert!(output.contains("e mais 2"), "{output}");
}

#[test]
fn json_has_the_documented_fields() {
    let root = sample();
    let args = ["scan", "--json", "--threads", "2", "--top", "2"];
    let (code, output, _) = hectare(&args, Some(root.path()));
    let report: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(code, 0);
    assert_eq!(report["format"], 1);
    assert_eq!(report["root"]["logical_bytes"], 120_001);
    assert_eq!(report["root"]["files"], 3);
    assert_eq!(report["root"]["complete"], true);
    assert_eq!(report["estimated"]["disk"], false);
    assert_eq!(report["issues"]["denied"], 0);
    let entries = report["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["name"], "grande");
    assert_eq!(entries[0]["kind"], "dir");
    assert_eq!(entries[1]["kind"], "file");
    assert!(entries[1]["modified"].as_i64().unwrap() > 1_700_000_000);
    assert!(entries[1].get("files").is_none());
    assert_eq!(entries[1]["online_only"], false);
    assert_eq!(entries[1]["compressed"], false);
}

#[test]
fn the_engine_can_be_chosen() {
    let root = sample();
    let report = |engine| {
        let args = ["scan", "--json", "--engine", engine];
        let (code, output, _) = hectare(&args, Some(root.path()));
        assert_eq!(code, 0);
        let report: Value = serde_json::from_str(&output).unwrap();
        assert_eq!(report["root"]["logical_bytes"], 120_001);
        report
    };
    for engine in ["auto", "folders"] {
        let report = report(engine);
        assert_eq!(report["engine"], "folders");
        assert_eq!(report["fallback"], Value::Null);
    }
    // Com administrador, a MFT funciona. Sem, o motivo aparece.
    let report = report("mft");
    match report["fallback"].as_str() {
        None => assert_eq!(report["engine"], "mft"),
        Some(reason) => {
            assert_eq!(report["engine"], "folders");
            let expected = if cfg!(windows) {
                "denied"
            } else {
                "unsupported"
            };
            assert_eq!(reason, expected);
            let (_, text, _) = hectare(&["scan", "--engine", "mft"], Some(root.path()));
            assert!(text.contains("Varredura pasta por pasta: "), "{text}");
        }
    }
}

#[test]
fn volumes_are_listed() {
    let (code, output, errors) = hectare(&["volumes", "--json"], None);
    assert_eq!((code, errors.as_str()), (0, ""));
    let report: Value = serde_json::from_str(&output).unwrap();
    let volumes = report["volumes"].as_array().unwrap();
    assert!(!volumes.is_empty());
    for volume in volumes {
        let size = |field: &str| volume[field].as_u64().unwrap();
        assert!(size("total_bytes") >= size("free_bytes"), "{volume}");
    }
    let (code, output, _) = hectare(&["volumes"], None);
    assert_eq!(code, 0);
    assert_eq!(output.lines().count(), volumes.len(), "{output}");
}

#[test]
fn errors_use_their_own_exit_codes() {
    let root = sample();
    let (code, output, errors) = hectare(&["scan"], Some(&root.path().join("nada")));
    assert_eq!((code, output.as_str()), (1, ""));
    assert!(
        errors.starts_with("erro: não foi possível abrir"),
        "{errors}"
    );

    let (code, _, errors) = hectare(&["scan"], Some(&root.path().join("medio.txt")));
    assert_eq!(code, 1);
    assert!(errors.contains("não é uma pasta"), "{errors}");

    for args in [
        &["scan"][..],
        &["scan", "--threads", "0", "."],
        &["outro"],
        &[],
    ] {
        assert_eq!(hectare(args, None).0, 2, "{args:?}");
    }
}

#[test]
#[cfg(unix)]
fn unread_folders_and_strange_names_are_reported() {
    use std::os::unix::{ffi::OsStringExt, fs::PermissionsExt};
    let root = sample();
    let denied = root.path().join("grande");
    let name = std::ffi::OsString::from_vec(b"\xFF\x1b".into());
    fs::write(root.path().join(name), vec![1; 200_000]).unwrap();
    let mode = |mode| fs::set_permissions(&denied, fs::Permissions::from_mode(mode)).unwrap();
    mode(0o000);
    let (code, text, _) = hectare(&["scan"], Some(root.path()));
    let (_, json, _) = hectare(&["scan", "--json"], Some(root.path()));
    mode(0o755);
    assert_eq!(code, 3);
    assert!(text.contains("grande/ (incompleta)"), "{text}");
    assert!(
        text.contains("(acesso negado)") && !text.contains('\x1b'),
        "{text}"
    );
    let report: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        report["entries"][0]["name_bytes"],
        serde_json::json!([255, 27])
    );
    assert_eq!(report["issues"]["details"][0]["kind"], "denied");
}

#[test]
#[cfg(windows)]
fn a_helper_without_a_channel_stops_without_a_word() {
    let channel = "0".repeat(32);
    let result = hectare(&["--hectare-helper", &channel, "4"], None);
    assert_eq!(result, (1, String::new(), String::new()));
}

#[test]
fn elevate_changes_nothing_for_a_folder() {
    let root = sample();
    let (code, output, errors) = hectare(&["scan", "--elevate"], Some(root.path()));
    assert_eq!((code, errors.as_str()), (0, ""));
    assert!(!output.contains("Varredura pasta por pasta"), "{output}");
}

#[test]
fn an_ignored_folder_is_marked() {
    let root = sample();
    let ignored = root.path().join("grande");
    let ignored = ignored.to_str().unwrap();
    let (code, output, _) = hectare(&["scan", "--ignore", ignored], Some(root.path()));
    assert_eq!(code, 0);
    assert!(output.contains("(ignorada)"), "{output}");
    let args = ["scan", "--json", "--ignore", ignored];
    let (_, output, _) = hectare(&args, Some(root.path()));
    let report: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(report["root"]["logical_bytes"], 20_001);
    let entries = report["entries"].as_array().unwrap();
    let ignored = entries.iter().find(|entry| entry["name"] == "grande");
    assert_eq!(ignored.unwrap()["ignored"], true);
}

#[test]
fn search_finds_by_name_and_size() {
    let root = sample();
    let folder = root.path().to_str().unwrap();
    let (code, output, _) = hectare(&["search", folder, "MÉDIO"], None);
    assert_eq!(code, 0);
    assert!(output.starts_with("1 arquivo encontrado,"), "{output}");
    assert!(output.contains("medio.txt"), "{output}");

    let (_, output, _) = hectare(&["search", folder, "--larger-than", "90KB"], None);
    assert!(output.starts_with("1 arquivo encontrado,"), "{output}");
    let path = Path::new(folder).join("grande").join("a.bin");
    assert!(output.contains(path.to_str().unwrap()), "{output}");

    let filters = ["search", folder, "--kind", "document", "--age", "month"];
    let (_, output, _) = hectare(&filters, None);
    assert!(output.starts_with("2 arquivos encontrados"), "{output}");
    let (_, output, _) = hectare(&["search", folder, "--unchanged-for", "1"], None);
    assert!(output.starts_with("0 arquivos encontrados"), "{output}");

    let (_, output, _) = hectare(&["search", folder, "--top", "1"], None);
    assert!(output.contains("e mais 2"), "{output}");
}

#[test]
fn search_exports_a_spreadsheet_or_data() {
    let root = sample();
    let folder = root.path().to_str().unwrap();
    let (code, output, _) = hectare(&["search", folder, "--json"], None);
    let data: Value = serde_json::from_str(&output).unwrap();
    assert_eq!((code, data["files"].as_array().unwrap().len()), (0, 3));
    assert_eq!(data["files"][0]["name"], "a.bin");

    let place = TempDir::new().unwrap();
    let file = place.path().join("lista.csv");
    let args = ["search", folder, "--csv", "--top", "2", "--output"];
    let (code, output, _) = hectare(&args, Some(&file));
    assert_eq!(code, 0);
    assert!(output.starts_with("2 arquivos em "), "{output}");
    let text = fs::read_to_string(&file).unwrap();
    assert_eq!(text.lines().count(), 3);
    assert!(text.contains("a.bin;"), "{text}");

    // Sem dizer o formato, não dá para gravar.
    let (code, ..) = hectare(&["search", folder, "--output"], Some(&file));
    assert_eq!(code, 2);
    let (code, ..) = hectare(&["search", folder, "--csv", "--json"], None);
    assert_eq!(code, 2);
    let missing = place.path().join("não existe/lista.csv");
    let (code, _, errors) = hectare(&args, Some(&missing));
    assert_eq!(code, 1, "{errors}");
}

#[test]
fn saves_and_compares_with_now() {
    let (root, place) = (sample(), TempDir::new().unwrap());
    let file = place.path().join("antes.hectare");
    let file = file.to_str().unwrap();
    let (code, output, errors) = hectare(&["save", "--output", file], Some(root.path()));
    assert_eq!((code, errors.as_str()), (0, ""));
    assert!(output.contains("antes.hectare"), "{output}");

    let (code, output, _) = hectare(&["diff", file], None);
    assert_eq!(code, 0);
    assert!(
        output.contains("0  novos") && output.contains("0  sumiram"),
        "{output}"
    );

    fs::remove_file(root.path().join("medio.txt")).unwrap();
    fs::write(root.path().join("grande/novo.bin"), vec![1; 300_000]).unwrap();
    let (code, output, _) = hectare(&["diff", file], None);
    assert_eq!(code, 0);
    let position = |text| output.find(text).unwrap_or_else(|| panic!("{output}"));
    assert!(position("novo.bin") < position("medio.txt"), "{output}");
    assert!(
        output.contains("1  novo ") && output.contains("1  sumiu "),
        "{output}"
    );

    let (_, output, _) = hectare(&["diff", file, file, "--json"], None);
    let report: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(report["items"].as_array().unwrap().len(), 0);

    let table = place.path().join("mudou.csv");
    let table = table.to_str().unwrap();
    let (_, output, _) = hectare(&["diff", file, "--csv", "--output", table], None);
    assert!(output.starts_with("2 arquivos em"), "{output}");
    assert!(fs::read_to_string(table).unwrap().contains("novo.bin;"));
}

#[test]
fn explains_what_cannot_be_compared() {
    let (root, other) = (sample(), sample());
    let place = TempDir::new().unwrap();
    let path = |name: &str| place.path().join(name).to_str().unwrap().to_owned();
    let (one, two, text) = (path("um"), path("dois"), path("texto"));
    hectare(&["save", "--output", &one], Some(root.path()));
    hectare(&["save", "--output", &two], Some(other.path()));
    fs::write(&text, "não é uma leitura").unwrap();
    for (args, problem) in [
        ([&one, &two], "pastas diferentes"),
        ([&one, &text], "não é uma leitura do Hectare"),
        ([&path("nenhum"), &one], "nenhum"),
    ] {
        let (code, output, errors) = hectare(&["diff", args[0], args[1]], None);
        assert_eq!((code, output.as_str()), (1, ""));
        assert!(errors.contains(problem), "{errors}");
    }
}
