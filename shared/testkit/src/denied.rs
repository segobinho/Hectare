//! Pasta que não pode ser aberta.

use std::path::Path;

/// Nega a leitura de uma pasta enquanto existir.
#[derive(Debug)]
pub struct Denied<'a>(&'a Path);

impl<'a> Denied<'a> {
    /// Nega a leitura de `path`.
    ///
    /// # Panics
    ///
    /// Se o sistema continuar permitindo.
    #[must_use]
    pub fn new(path: &'a Path) -> Self {
        set(path, true);
        let denied = Self(path);
        assert!(
            std::fs::read_dir(path).is_err(),
            "o teste não conseguiu negar o acesso"
        );
        denied
    }
}

impl Drop for Denied<'_> {
    fn drop(&mut self) {
        set(self.0, false);
    }
}

#[cfg(unix)]
fn set(path: &Path, denied: bool) {
    use std::os::unix::fs::PermissionsExt;
    let mode = if denied { 0o000 } else { 0o755 };
    let changed = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
    assert!(changed.is_ok(), "{changed:?}");
}

#[cfg(windows)]
fn set(path: &Path, denied: bool) {
    // S-1-1-0 é o grupo "Todos" em qualquer idioma.
    let change: &[&str] = if denied {
        &["/deny", "*S-1-1-0:(RD)"]
    } else {
        &["/remove:d", "*S-1-1-0"]
    };
    let mut command = std::process::Command::new("icacls");
    let output = command.arg(path).args(change).output();
    assert!(
        output.as_ref().is_ok_and(|output| output.status.success()),
        "{output:?}"
    );
}
