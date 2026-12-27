//! Regras de organização das pastas, descritas em `docs/organizacao.md`.
//!
//! As regras são conferidas pelo caminho e pelas dependências de cada crate,
//! lidos de `cargo metadata`.

use serde_json::Value;
use std::{collections::BTreeMap, error::Error, path::Path, process::Command};

#[cfg(test)]
mod tests;

/// Crates de `shared` que podem usar o GPUI.
const SHARED_WITH_GPUI: [&str; 4] = ["charts", "design", "exporter", "session"];

/// Lugar de um crate na estrutura do projeto.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Place {
    App { name: String },
    Shared { name: String },
    Logic { slice: String },
    Screen { slice: String },
}

impl Place {
    /// Lê o lugar a partir da pasta do crate, relativa à raiz do projeto.
    fn from_dir(dir: &Path) -> Option<Self> {
        let parts: Vec<&str> = dir
            .iter()
            .map(|part| part.to_str())
            .collect::<Option<_>>()?;
        match parts[..] {
            ["apps", name] => Some(Self::App { name: name.into() }),
            ["shared", name] => Some(Self::Shared { name: name.into() }),
            ["features", slice, "ui"] => Some(Self::Screen {
                slice: slice.into(),
            }),
            ["features", slice, _] => Some(Self::Logic {
                slice: slice.into(),
            }),
            _ => None,
        }
    }

    fn may_use_gpui(&self) -> bool {
        match self {
            Self::App { name } => name == "desktop",
            Self::Shared { name } => SHARED_WITH_GPUI.contains(&name.as_str()),
            Self::Logic { .. } => false,
            Self::Screen { .. } => true,
        }
    }

    fn may_use(&self, other: &Self, only_in_tests: bool) -> bool {
        if matches!(other, Self::Shared { name } if name == "testkit") {
            return only_in_tests;
        }
        // Sem isto, o GPUI chegaria de forma indireta, por exemplo pelo `design`.
        if other.may_use_gpui() && !self.may_use_gpui() {
            return false;
        }
        match (self, other) {
            (_, Self::App { .. }) => false,
            (Self::App { .. }, _)
            | (Self::Shared { .. } | Self::Screen { .. }, Self::Shared { .. }) => true,
            (Self::Logic { .. }, Self::Shared { name }) => name == "core",
            (Self::Logic { slice } | Self::Screen { slice }, Self::Logic { slice: other }) => {
                slice == other
            }
            (Self::Shared { .. } | Self::Logic { .. } | Self::Screen { .. }, _) => false,
        }
    }

    /// Pasta que precisa ter um `README.md`.
    fn documented_dir(&self) -> String {
        match self {
            Self::App { name } => format!("apps/{name}"),
            Self::Shared { name } => format!("shared/{name}"),
            Self::Logic { slice } | Self::Screen { slice } => format!("features/{slice}"),
        }
    }
}

/// Dados de um crate usados pelas regras.
#[derive(Debug)]
struct Package {
    name: String,
    dir: String,
    dependencies: Vec<Dependency>,
}

#[derive(Debug)]
struct Dependency {
    name: String,
    only_in_tests: bool,
}

/// Confere o projeto que fica em `root` e devolve uma frase por problema.
///
/// # Errors
///
/// Falha se o `cargo metadata` não puder ser executado ou lido.
pub fn violations(root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let packages = read_packages(root)?;
    let mut problems = check(&packages);
    for package in &packages {
        let Some(place) = Place::from_dir(Path::new(&package.dir)) else {
            continue;
        };
        let readme = format!("{}/README.md", place.documented_dir());
        if !root.join(&readme).is_file() {
            problems.push(format!("falta o arquivo {readme}"));
        }
    }
    problems.sort();
    problems.dedup();
    Ok(problems)
}

/// Aplica as regras que dependem só do lugar e das dependências.
fn check(packages: &[Package]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut places = BTreeMap::new();
    for package in packages {
        match Place::from_dir(Path::new(&package.dir)) {
            Some(place) => _ = places.insert(package.name.as_str(), place),
            None => problems.push(format!(
                "{} está em uma pasta fora do padrão: {}",
                package.name, package.dir
            )),
        }
    }
    for package in packages {
        let Some(place) = places.get(package.name.as_str()) else {
            continue;
        };
        for dependency in &package.dependencies {
            let allowed = match places.get(dependency.name.as_str()) {
                Some(other) => place.may_use(other, dependency.only_in_tests),
                None => !dependency.name.starts_with("gpui") || place.may_use_gpui(),
            };
            if !allowed {
                problems.push(format!(
                    "{} não pode depender de {}",
                    package.name, dependency.name
                ));
            }
        }
    }
    problems
}

fn read_packages(root: &Path) -> Result<Vec<Package>, Box<dyn Error>> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args(["metadata", "--no-deps", "--format-version=1", "--offline"])
        .current_dir(root)
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into());
    }
    parse_metadata(&serde_json::from_slice(&output.stdout)?)
        .ok_or_else(|| "saída inesperada do cargo metadata".into())
}

/// Extrai de `cargo metadata` só o que as regras usam.
fn parse_metadata(metadata: &Value) -> Option<Vec<Package>> {
    let root = Path::new(metadata["workspace_root"].as_str()?);
    metadata["packages"]
        .as_array()?
        .iter()
        .map(|package| {
            let manifest = Path::new(package["manifest_path"].as_str()?);
            let dir = manifest.parent()?.strip_prefix(root).ok()?;
            let dependencies = package["dependencies"]
                .as_array()?
                .iter()
                .map(|dependency| {
                    Some(Dependency {
                        name: dependency["name"].as_str()?.into(),
                        only_in_tests: dependency["kind"].as_str() == Some("dev"),
                    })
                })
                .collect::<Option<_>>()?;
            Some(Package {
                name: package["name"].as_str()?.into(),
                dir: dir.to_str()?.into(),
                dependencies,
            })
        })
        .collect()
}
