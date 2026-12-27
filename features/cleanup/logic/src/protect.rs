//! Os lugares que nunca saem na limpeza. A lista aprovada está em
//! `docs/caminhos-protegidos.md`.

use crate::{
    Target,
    sys::{Facts, Kind, is_volume_link},
};
use hectare_core::{EntryKind, ItemPath};
use std::{
    collections::HashMap,
    env, fmt, fs, io,
    path::{Path, PathBuf},
};

#[cfg_attr(windows, path = "protect/windows.rs")]
#[cfg_attr(unix, path = "protect/unix.rs")]
mod places;
#[cfg(test)]
mod tests;

/// Não foi possível saber quais lugares proteger, então nada pode ser apagado.
#[derive(Debug)]
pub struct GuardError(io::Error);

impl fmt::Display for GuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "não foi possível achar as pastas protegidas: {}", self.0)
    }
}

impl std::error::Error for GuardError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

/// Um item que a lista de limpeza não aceita.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// Endereço do item.
    pub item: ItemPath,
    /// A pasta fica, mas o que está dentro dela pode sair.
    pub contents_may_leave: bool,
}

/// Os lugares protegidos deste computador.
///
/// Todos os caminhos são guardados como o disco os conhece, sem links, nomes
/// curtos ou `..`, e em maiúsculas no Windows. O item passa pelo mesmo preparo
/// antes de comparar.
#[derive(Clone, Debug)]
pub struct Guard {
    /// Nada sai daqui, nem o que está dentro.
    whole: Vec<PathBuf>,
    /// A pasta fica, mas o que está dentro pode sair.
    kept: Vec<PathBuf>,
    /// Pastas pessoais. Têm regras para o que há dentro.
    homes: Vec<PathBuf>,
    /// Pastas que um serviço de nuvem copia para outros aparelhos.
    clouds: Vec<PathBuf>,
}

impl Guard {
    /// Procura os lugares deste computador. `own` são as pastas do próprio
    /// programa, como a das preferências.
    ///
    /// # Errors
    ///
    /// Falha se a pasta pessoal ou algum lugar conhecido não puder ser lido.
    pub fn new(own: &[PathBuf]) -> Result<Self, GuardError> {
        Self::find(own).map_err(GuardError)
    }

    fn find(own: &[PathBuf]) -> io::Result<Self> {
        let home = dirs::home_dir().ok_or(io::ErrorKind::NotFound)?;
        let known = [
            dirs::desktop_dir(),
            dirs::document_dir(),
            dirs::download_dir(),
            dirs::picture_dir(),
            dirs::audio_dir(),
            dirs::video_dir(),
            dirs::public_dir(),
            dirs::data_local_dir(),
            dirs::data_dir(),
            dirs::config_dir(),
        ];
        let clouds = places::clouds();
        let kept = known.into_iter().flatten().chain(clouds.iter().cloned());
        let kept = kept.chain(places::kept(&home));
        let kept = resolve(kept)?;
        let mut whole = resolve(own.iter().cloned().chain(places::whole()))?;
        whole.push(program(&fs::canonicalize(env::current_exe()?)?, &kept));
        Ok(Self {
            whole,
            kept,
            // Sem ela, as regras da pasta pessoal não valeriam.
            homes: vec![fold(&fs::canonicalize(&home)?)],
            clouds: resolve(clouds)?,
        })
    }

    /// Indica se um item não pode sair. `path` já vem de [`fs::canonicalize`],
    /// menos o último nome, que pode ser de um link.
    pub(crate) fn protects(&self, path: &Path, facts: &Facts) -> bool {
        let folded = fold(path);
        let holds = |place: &PathBuf| place.starts_with(&folded);
        if folded.parent().is_none()
            || self.whole.iter().any(|w| folded.starts_with(w) || holds(w))
            || self.kept.iter().chain(&self.homes).any(holds)
        {
            return true;
        }
        let mut homes = self.homes.iter();
        homes.any(|home| {
            let inside = folded.strip_prefix(home);
            inside.is_ok_and(places::is_kept_in_home)
        }) || places::is_kept_on_any_disk(&folded, facts)
            || facts.kind == Kind::Mount
            || (facts.kind == Kind::DirLink && is_volume_link(path))
    }

    /// Diz, antes de conferir no disco, quais itens não podem sair. Serve para
    /// avisar cedo: [`prepare`](crate::prepare) confere tudo de novo.
    #[must_use]
    pub fn refusals(&self, targets: &[Target]) -> Vec<Refusal> {
        let mut roots = HashMap::new();
        let mut refusals = Vec::new();
        for target in targets {
            let root = roots.entry(&target.root).or_insert_with(|| {
                // Um lugar que sumiu é avisado na conferência.
                fs::canonicalize(&target.root).ok()
            });
            let Some((root, inside)) = root.as_ref().zip(target.inside.as_ref()) else {
                continue;
            };
            let path = root.join(inside);
            let facts = Facts::guess(match target.kind {
                EntryKind::Dir => Kind::Dir,
                _ => Kind::File,
            });
            if self.protects(&path, &facts) {
                refusals.push(Refusal {
                    item: target.item.clone(),
                    contents_may_leave: facts.kind == Kind::Dir
                        && !self.protects(&path.join("_"), &facts),
                });
            }
        }
        refusals
    }

    /// Indica se um serviço de nuvem cuida deste lugar.
    pub(crate) fn is_cloud(&self, path: &Path) -> bool {
        let path = fold(path);
        self.clouds.iter().any(|cloud| path.starts_with(cloud))
    }
}

/// A pasta do próprio programa. Se ele está solto em um lugar como Downloads,
/// só o arquivo dele fica protegido, e não tudo que há ali.
fn program(file: &Path, kept: &[PathBuf]) -> PathBuf {
    let file = fold(file);
    match file.parent() {
        Some(folder) if folder.parent().is_some() && !kept.iter().any(|k| k == folder) => {
            folder.to_owned()
        }
        _ => file,
    }
}

/// Troca cada lugar pelo caminho que o disco conhece. O que não existe não
/// precisa de proteção. Qualquer outra falha interrompe.
fn resolve(places: impl IntoIterator<Item = PathBuf>) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for place in places {
        match fs::canonicalize(&place) {
            Ok(place) => found.push(fold(&place)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(found)
}

/// Forma usada para comparar. O Windows não diferencia maiúsculas.
fn fold(path: &Path) -> PathBuf {
    if cfg!(windows) {
        path.to_string_lossy().to_uppercase().into()
    } else {
        path.to_owned()
    }
}
