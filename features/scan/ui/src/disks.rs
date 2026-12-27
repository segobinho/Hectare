//! Os discos e o nome de cada lugar.

use gpui_kit::SharedString;
use hectare_core::ByteSize;
use hectare_scan::Volume;
use hectare_session::DiskSpace;
use rust_i18n::t;
use std::path::Path;

#[cfg(test)]
mod tests;

/// Os discos encontrados.
#[derive(Clone, Debug, Default)]
pub(crate) enum Disks {
    /// Ainda procurando pela primeira vez.
    #[default]
    Loading,
    Ready(Vec<Volume>),
    /// O sistema não informou a lista.
    Failed,
}

impl Disks {
    pub fn list(&self) -> &[Volume] {
        match self {
            Self::Ready(volumes) => volumes,
            Self::Loading | Self::Failed => &[],
        }
    }

    /// Espaço usado do disco que começa em `path`. Em uma pasta comum, não dá
    /// para saber antes de ler.
    pub fn used(&self, path: &Path) -> Option<ByteSize> {
        self.volume(path).map(used)
    }

    /// Espaço do disco que começa em `path`.
    pub fn space(&self, path: &Path) -> Option<DiskSpace> {
        let volume = self.volume(path)?;
        Some(DiskSpace {
            total: volume.total,
            free: volume.free,
        })
    }

    fn volume(&self, path: &Path) -> Option<&Volume> {
        self.list().iter().find(|volume| volume.root == path)
    }
}

pub(crate) fn used(volume: &Volume) -> ByteSize {
    ByteSize::new(volume.total.bytes().saturating_sub(volume.free.bytes()))
}

/// "Disco C:" para um disco do Windows, e o caminho para o resto.
#[must_use]
pub fn place_name(path: &Path) -> SharedString {
    let text = path.to_string_lossy();
    match text.strip_suffix(":\\") {
        Some(letter) if letter.chars().count() == 1 => {
            t!("disk.name", letter = format!("{letter}:")).into()
        }
        _ => text.into_owned().into(),
    }
}
