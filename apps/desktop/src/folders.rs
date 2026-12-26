//! Onde o Hectare guarda as preferências e procura os temas da pessoa.

use std::{env, ffi::OsString, path::PathBuf};

/// Pasta de configuração do Hectare. `None` se o sistema não informar a do
/// usuário, e então nada é guardado.
pub fn config() -> Option<PathBuf> {
    let folder = if cfg!(windows) {
        variable("APPDATA")?
    } else if cfg!(target_os = "macos") {
        home()?.join("Library/Application Support")
    } else {
        // A especificação XDG manda ignorar um caminho relativo.
        variable("XDG_CONFIG_HOME")
            .filter(|path| path.is_absolute())
            .or_else(|| Some(home()?.join(".config")))?
    };
    Some(folder.join("Hectare"))
}

fn home() -> Option<PathBuf> {
    variable("HOME")
}

fn variable(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|value: &OsString| !value.is_empty())
        .map(PathBuf::from)
}
