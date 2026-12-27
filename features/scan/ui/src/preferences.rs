//! O que a leitura lembra de uma vez para outra.

use hectare_core::ByteSize;
use serde::{Deserialize, Serialize, Serializer};
use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(test)]
mod tests;

/// Quantos lugares lidos são lembrados.
const RECENTS: usize = 5;

/// Escolhas e lugares recentes. Fica só neste computador.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReadingPreferences {
    /// Pedir permissão ao Windows para ler a tabela de arquivos de um disco
    /// NTFS inteiro.
    pub fast_read: bool,
    /// Acompanhar o que foi lido e reler as pastas que mudarem.
    pub follow: bool,
    /// Pastas que não devem ser lidas.
    #[serde(serialize_with = "readable_paths")]
    pub ignored: Vec<PathBuf>,
    /// Lugares lidos, do mais novo para o mais antigo.
    pub recent: Vec<Recent>,
}

/// Um lugar que já foi lido.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recent {
    /// Caminho no sistema.
    pub path: PathBuf,
    /// Espaço que ocupava, em bytes.
    pub disk: u64,
    /// Quando foi lido, em segundos desde 1970.
    pub read_at: u64,
}

impl Default for ReadingPreferences {
    fn default() -> Self {
        Self {
            fast_read: true,
            follow: true,
            ignored: Vec::new(),
            recent: Vec::new(),
        }
    }
}

impl ReadingPreferences {
    pub(crate) fn remember(&mut self, path: &Path, disk: ByteSize) {
        // O arquivo de preferências é texto e não guardaria outro tipo de nome.
        if path.to_str().is_none() {
            return;
        }
        self.recent.retain(|recent| recent.path != path);
        self.recent.insert(
            0,
            Recent {
                path: path.to_owned(),
                disk: disk.bytes(),
                read_at: now(),
            },
        );
        self.recent.truncate(RECENTS);
    }

    pub(crate) fn last_read(&self, path: &Path) -> Option<&Recent> {
        self.recent.iter().find(|recent| recent.path == path)
    }
}

impl Recent {
    /// Dias inteiros desde a leitura.
    pub(crate) fn days(&self) -> u64 {
        const DAY: u64 = 24 * 60 * 60;
        now().saturating_sub(self.read_at) / DAY
    }
}

fn now() -> u64 {
    // Um relógio anterior a 1970 só estraga a data mostrada.
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Deixa de fora os caminhos que não são texto. Eles valem até o programa
/// fechar, e não impedem guardar o resto.
fn readable_paths<S: Serializer>(paths: &[PathBuf], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(paths.iter().filter_map(|path| path.to_str()))
}
