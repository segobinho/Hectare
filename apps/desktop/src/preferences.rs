//! Lê e guarda as preferências em um arquivo JSON.

use hectare_design::Look;
use hectare_explore_ui::ExplorePreferences;
use hectare_scan_ui::ReadingPreferences;
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[cfg(test)]
mod tests;

const FILE: &str = "preferences.json";
const DAMAGED: &str = "preferences-damaged.json";
const THEMES: &str = "themes";

/// Tudo o que o programa lembra. Um campo ausente fica com o valor padrão.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub look: Look,
    pub reading: ReadingPreferences,
    pub explore: ExplorePreferences,
}

/// As preferências e a pasta em que elas ficam.
#[derive(Debug, Default)]
pub struct Store {
    folder: Option<PathBuf>,
    preferences: Preferences,
    damage: Option<Damage>,
}

/// O arquivo não pôde ser usado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Damage {
    /// Cópia do arquivo antigo, se deu para fazer.
    pub backup: Option<PathBuf>,
}

/// Uma gravação pronta para rodar fora da janela.
#[derive(Debug)]
pub struct Save {
    folder: PathBuf,
    preferences: Preferences,
}

impl Store {
    /// Lê as preferências da pasta. Sem arquivo, usa os valores padrão.
    pub fn open(folder: Option<PathBuf>) -> Self {
        let Some(folder) = folder else {
            return Self::default();
        };
        let file = folder.join(FILE);
        let read = match fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| ()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Preferences::default()),
            Err(_) => Err(()),
        };
        let (preferences, damage) = match read {
            Ok(preferences) => (preferences, None),
            Err(()) => {
                let backup = folder.join(DAMAGED);
                let backup = fs::copy(&file, &backup).is_ok().then_some(backup);
                (Preferences::default(), Some(Damage { backup }))
            }
        };
        Self {
            folder: Some(folder),
            preferences,
            damage,
        }
    }

    pub const fn preferences(&self) -> &Preferences {
        &self.preferences
    }

    pub const fn damage(&self) -> Option<&Damage> {
        self.damage.as_ref()
    }

    /// Pasta das preferências.
    pub fn folder(&self) -> Option<PathBuf> {
        self.folder.clone()
    }

    /// Pasta em que a pessoa coloca os próprios temas.
    pub fn themes_folder(&self) -> Option<PathBuf> {
        Some(self.folder.as_ref()?.join(THEMES))
    }

    /// Troca as preferências. Devolve a gravação, se algo mudou e há onde
    /// guardar.
    pub fn change(&mut self, preferences: Preferences) -> Option<Save> {
        if preferences == self.preferences {
            return None;
        }
        self.preferences = preferences.clone();
        Some(Save {
            folder: self.folder.clone()?,
            preferences,
        })
    }
}

impl Save {
    /// Grava em um arquivo novo e só então o põe no lugar do antigo. Assim, uma
    /// queda de energia não deixa o arquivo pela metade.
    pub fn run(self) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let new = self.folder.join("preferences.new.json");
        let mut text = serde_json::to_vec_pretty(&self.preferences)?;
        text.push(b'\n');
        write_synced(&new, &text)?;
        fs::rename(new, self.folder.join(FILE))
    }
}

fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use io::Write as _;
    let mut file = fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}
