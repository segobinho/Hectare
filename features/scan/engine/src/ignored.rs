//! Pastas que ficam de fora da varredura a pedido.

use std::path::{Component, Path, PathBuf, absolute};

#[cfg(test)]
mod tests;

/// As pastas pedidas, como uma árvore só com os caminhos até elas.
///
/// Cada pasta lida sabe em que ponto desta árvore está. Quase todas estão fora
/// dela, e para essas não há nenhuma comparação.
#[derive(Debug)]
pub(crate) struct Ignored {
    folders: Vec<Folder>,
}

/// Um ponto de [`Ignored`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Spot(usize);

#[derive(Debug, Default)]
struct Folder {
    name: Box<[u8]>,
    inside: Vec<Spot>,
    is_ignored: bool,
}

/// O que fazer com uma subpasta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    /// Mostrar, mas não ler.
    Skip,
    /// Ler, e conferir as subpastas dela a partir deste ponto, se houver.
    Read(Option<Spot>),
}

impl Ignored {
    /// Lê tudo.
    pub(crate) const fn none() -> Self {
        Self {
            folders: Vec::new(),
        }
    }

    /// Prepara as pastas de `paths` que estão dentro de `root`, um caminho
    /// absoluto. As outras não fazem diferença, nem a própria `root`.
    pub(crate) fn new(root: &Path, paths: &[PathBuf]) -> Self {
        let mut ignored = Self::none();
        for path in paths {
            let path = absolute(path);
            let names = path.iter().filter_map(|path| names_inside(root, path));
            for names in names.filter(|names| !names.is_empty()) {
                ignored.add(&names);
            }
        }
        ignored
    }

    fn add(&mut self, names: &[&[u8]]) {
        if self.folders.is_empty() {
            self.folders.push(Folder::default());
        }
        let mut spot = Spot(0);
        for name in names {
            spot = self.find(spot, name).unwrap_or_else(|| {
                let new = Spot(self.folders.len());
                self.folders.push(Folder {
                    name: (*name).into(),
                    ..Folder::default()
                });
                self.folders[spot.0].inside.push(new);
                new
            });
        }
        self.folders[spot.0].is_ignored = true;
    }

    /// Ponto da pasta em que a varredura começa.
    pub(crate) fn start(&self) -> Option<Spot> {
        (!self.folders.is_empty()).then_some(Spot(0))
    }

    /// Decide sobre a subpasta `name` da pasta que está em `spot`.
    pub(crate) fn decide(&self, spot: Option<Spot>, name: &[u8]) -> Decision {
        match spot.and_then(|spot| self.find(spot, name)) {
            Some(found) if self.folders[found.0].is_ignored => Decision::Skip,
            found => Decision::Read(found),
        }
    }

    fn find(&self, spot: Spot, name: &[u8]) -> Option<Spot> {
        let inside = self.folders[spot.0].inside.iter().copied();
        inside
            .into_iter()
            .find(|inside| is_same_name(&self.folders[inside.0].name, name))
    }
}

/// Nomes de `root` até `path`, ou `None` se ele estiver em outro lugar.
fn names_inside<'a>(root: &Path, path: &'a Path) -> Option<Vec<&'a [u8]>> {
    let mut path = path.components();
    for expected in root.components() {
        if !is_same_name(bytes(expected), bytes(path.next()?)) {
            return None;
        }
    }
    Some(path.map(bytes).collect())
}

fn bytes(component: Component<'_>) -> &[u8] {
    component.as_os_str().as_encoded_bytes()
}

/// Compara como o sistema: o Windows não diferencia maiúsculas.
fn is_same_name(a: &[u8], b: &[u8]) -> bool {
    if a == b || !cfg!(windows) {
        return a == b;
    }
    let (Ok(a), Ok(b)) = (std::str::from_utf8(a), std::str::from_utf8(b)) else {
        return false;
    };
    let upper = |name: &str| {
        name.chars()
            .flat_map(char::to_uppercase)
            .collect::<String>()
    };
    upper(a) == upper(b)
}
