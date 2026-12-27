//! Letras, ícones e símbolo que vão dentro do programa.

use gpui_kit::{
    App, AssetSource, Result, SharedString,
    assets::{Assets as KitAssets, icon_assets},
};
use std::borrow::Cow;

#[cfg(test)]
mod tests;

/// Caminho do símbolo do programa.
pub const LOGO: &str = "hectare/logo.svg";

const LOGO_FILE: &[u8] = include_bytes!("../assets/logo.svg");

const FONTS: [&[u8]; 5] = [
    include_bytes!("../assets/fonts/Figtree.ttf"),
    include_bytes!("../assets/fonts/Inter.ttf"),
    include_bytes!("../assets/fonts/IBMPlexSans.ttf"),
    include_bytes!("../assets/fonts/AtkinsonHyperlegible-Regular.ttf"),
    include_bytes!("../assets/fonts/AtkinsonHyperlegible-Bold.ttf"),
];

// Só os que as telas usam. O catálogo inteiro tem mais de 1.700.
icon_assets!(
    Icons,
    [
        ArrowDown,
        ArrowLeft,
        ArrowRight,
        ArrowUp,
        Check,
        CircleCheck,
        CircleX,
        ClockAlert,
        Cloud,
        Copy,
        CornerDownRight,
        Download,
        ExternalLink,
        File,
        FileClock,
        FileX,
        Folder,
        FolderOpen,
        HardDrive,
        Info,
        Lock,
        Minus,
        Plus,
        RefreshCw,
        Save,
        Search,
        SearchX,
        Settings,
        Shield,
        Trash,
        TriangleAlert,
        Unplug,
        Usb,
        X,
    ]
);

/// Fonte de imagens do programa: as daqui e as dos componentes prontos.
#[derive(Clone, Copy, Debug, Default)]
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == LOGO {
            return Ok(Some(Cow::Borrowed(LOGO_FILE)));
        }
        match Icons.load(path)? {
            Some(icon) => Ok(Some(icon)),
            None => KitAssets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut names = Icons.list(path)?;
        names.extend(KitAssets.list(path)?);
        Ok(names)
    }
}

/// Registra as letras dos temas.
///
/// # Errors
///
/// Falha se o sistema recusar um dos arquivos de letra.
pub fn load_fonts(cx: &App) -> Result<()> {
    cx.text_system()
        .add_fonts(FONTS.map(Cow::Borrowed).to_vec())
}
