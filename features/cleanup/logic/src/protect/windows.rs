//! Lugares protegidos do Windows.
//!
//! Os do sistema valem pelo nome em qualquer disco. Assim, continuam
//! protegidos mesmo se as variáveis do sistema estiverem erradas, e também em
//! um disco com outro Windows.

use crate::sys::Facts;
use std::{
    env,
    path::{Component, Path, PathBuf},
};

/// Na raiz de um disco, nada sai destas pastas.
const WHOLE: [&str; 11] = [
    "WINDOWS",
    "PROGRAM FILES",
    "PROGRAM FILES (X86)",
    "PROGRAM FILES (ARM)",
    "SYSTEM VOLUME INFORMATION",
    "$RECYCLE.BIN",
    "RECOVERY",
    "BOOT",
    "EFI",
    "$WINREAGENT",
    "$EXTEND",
];

/// Na raiz de um disco, estes ficam.
const KEPT: [&str; 11] = [
    "USERS",
    "PROGRAMDATA",
    "DOCUMENTS AND SETTINGS",
    "PAGEFILE.SYS",
    "HIBERFIL.SYS",
    "SWAPFILE.SYS",
    "BOOTMGR",
    "BOOTNXT",
    "BCD",
    "DUMPSTACK.LOG",
    "DUMPSTACK.LOG.TMP",
];

pub(super) fn whole() -> Vec<PathBuf> {
    let names = [
        "SystemRoot",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramW6432",
    ];
    let mut places: Vec<PathBuf> = names.into_iter().filter_map(variable).collect();
    if let Some(data) = variable("ProgramData") {
        places.extend(["Microsoft", "Package Cache"].map(|name| data.join(name)));
    }
    places
}

pub(super) fn kept(home: &Path) -> Vec<PathBuf> {
    let users = home.parent().map(Path::to_owned);
    let data = variable("ProgramData");
    let public = variable("PUBLIC");
    [users, data, public].into_iter().flatten().collect()
}

pub(super) fn clouds() -> Vec<PathBuf> {
    let names = ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"];
    names.into_iter().filter_map(variable).collect()
}

fn variable(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(env::var_os(name)?);
    path.is_absolute().then_some(path)
}

/// O que nunca sai de uma pasta pessoal. `inside` é o caminho a partir dela.
pub(super) fn is_kept_in_home(inside: &Path) -> bool {
    let names: Vec<_> = names(inside);
    match names[..] {
        [] | ["APPDATA"] | ["APPDATA", "LOCAL" | "LOCALLOW" | "ROAMING"] => true,
        ["APPDATA", "LOCAL" | "ROAMING", "MICROSOFT", ..] => true,
        // Os nomes no disco são sempre em inglês. O Explorador só mostra a
        // tradução.
        ["DESKTOP" | "DOCUMENTS" | "DOWNLOADS" | "PICTURES" | "MUSIC" | "VIDEOS" | "ONEDRIVE"] => {
            true
        }
        // As configurações da conta, com os arquivos de apoio delas.
        [name] => name.starts_with("NTUSER.") || name.starts_with("ONEDRIVE - "),
        _ => false,
    }
}

pub(super) fn is_kept_on_any_disk(path: &Path, facts: &Facts) -> bool {
    let names = names(path);
    match names[..] {
        [] => true,
        [first, ..] if WHOLE.contains(&first) => true,
        ["PROGRAMDATA", "MICROSOFT" | "PACKAGE CACHE", ..] => true,
        // `$` marca os arquivos do próprio NTFS e as sobras do instalador.
        [name] => KEPT.contains(&name) || name.starts_with('$') || facts.is_system,
        ["USERS", _] => true,
        ["USERS", _, ..] => is_kept_in_home(&names[2..].iter().collect::<PathBuf>()),
        // Atalhos antigos do Windows, como "Meus Documentos".
        _ => facts.is_system && facts.kind.is_link(),
    }
}

fn names(path: &Path) -> Vec<&str> {
    path.components()
        .filter_map(|part| match part {
            // `fold` já devolveu texto válido.
            Component::Normal(name) => name.to_str(),
            _ => None,
        })
        .collect()
}
