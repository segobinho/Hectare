use super::Assets;
use gpui_kit::{AssetSource as _, assets::IconName};
use std::{collections::BTreeSet, fs, path::PathBuf};

/// Um ícone que não vai dentro do programa deixa um espaço vazio, sem erro.
#[test]
fn every_icon_on_the_screens_goes_with_the_program() {
    let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let mut folders = Vec::from(["apps", "features", "shared"].map(|name| root.join(name)));
    let mut used = BTreeSet::new();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let code = fs::read_to_string(path).unwrap();
                used.extend(code.split("IconName::").skip(1).map(|rest| {
                    let end = rest.find(|letter: char| !letter.is_alphanumeric());
                    rest[..end.unwrap_or(rest.len())].to_owned()
                }));
            }
        }
    }
    let missing: Vec<_> = IconName::ALL
        .iter()
        .filter(|icon| used.contains(&format!("{icon:?}")))
        .filter(|icon| !matches!(Assets.load(&icon.path()), Ok(Some(_))))
        .collect();
    assert!(used.len() > 10, "a procura não achou os ícones");
    assert!(missing.is_empty(), "faltam em `Icons`: {missing:?}");
}
