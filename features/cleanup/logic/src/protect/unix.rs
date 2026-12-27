//! Lugares protegidos do Linux.

use crate::sys::Facts;
use std::path::{Path, PathBuf};

const WHOLE: [&str; 16] = [
    "/bin",
    "/boot",
    "/dev",
    "/etc",
    "/lib",
    "/lib32",
    "/lib64",
    "/opt",
    "/proc",
    "/run",
    "/sbin",
    "/snap",
    "/sys",
    "/usr",
    "/var/lib",
    "/lost+found",
];

const KEPT: [&str; 7] = ["/home", "/media", "/mnt", "/root", "/srv", "/tmp", "/var"];

pub(super) fn whole() -> Vec<PathBuf> {
    // `/media` e `/run/media` recebem os discos da pessoa. O segundo está em
    // `/run`, que fica protegido por inteiro.
    WHOLE.map(PathBuf::from).to_vec()
}

pub(super) fn kept(_: &Path) -> Vec<PathBuf> {
    KEPT.map(PathBuf::from).to_vec()
}

pub(super) fn clouds() -> Vec<PathBuf> {
    Vec::new()
}

/// O que nunca sai de uma pasta pessoal. `inside` é o caminho a partir dela.
pub(super) fn is_kept_in_home(inside: &Path) -> bool {
    [".cache", ".config", ".local", ".local/share"]
        .iter()
        .any(|kept| inside == Path::new(kept))
}

pub(super) fn is_kept_on_any_disk(path: &Path, _: &Facts) -> bool {
    // A pasta de outra pessoa.
    path.parent() == Some(Path::new("/home"))
}
