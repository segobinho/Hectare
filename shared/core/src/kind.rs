//! Tipo de arquivo, pela extensão.

use crate::{Entry, Extension};

#[cfg(test)]
mod tests;

/// Tipo de um arquivo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileKind {
    /// Vídeos.
    Video,
    /// Fotos, desenhos e outras imagens.
    Image,
    /// Músicas e gravações.
    Audio,
    /// Textos, planilhas, apresentações e livros.
    Document,
    /// Arquivos compactados e imagens de disco.
    Archive,
    /// Programas, instaladores e as bibliotecas deles.
    Program,
    /// Código-fonte e arquivos de configuração.
    Code,
    /// Extensão desconhecida ou item sem extensão.
    Other,
}

impl FileKind {
    /// Todos os tipos, na ordem da legenda.
    pub const ALL: [Self; 8] = [
        Self::Video,
        Self::Image,
        Self::Audio,
        Self::Document,
        Self::Archive,
        Self::Program,
        Self::Code,
        Self::Other,
    ];

    /// Tipo de um item. Pastas, links e itens especiais são [`Self::Other`].
    #[must_use]
    pub fn of(entry: &Entry<'_>) -> Self {
        Self::of_extension(entry.extension())
    }

    /// Tipo de uma extensão da árvore. Serve para fazer a conta uma vez por
    /// extensão, com [`Tree::extensions`](crate::Tree::extensions).
    #[must_use]
    pub fn of_extension(extension: Extension<'_>) -> Self {
        match extension {
            Extension::Known(extension) => Self::from_extension(extension),
            Extension::None | Extension::Other => Self::Other,
        }
    }

    /// Tipo de uma extensão, sem o ponto e em minúsculas.
    ///
    /// Quando uma extensão tem dois usos, vale o mais comum. `ts`, por exemplo,
    /// conta como código, e não como vídeo.
    #[must_use]
    pub fn from_extension(extension: &[u8]) -> Self {
        match extension {
            b"3gp" | b"avi" | b"flv" | b"m2ts" | b"m4v" | b"mkv" | b"mov" | b"mp4" | b"mpeg"
            | b"mpg" | b"mts" | b"ogv" | b"vob" | b"webm" | b"wmv" => Self::Video,

            b"ai" | b"arw" | b"avif" | b"bmp" | b"cr2" | b"cr3" | b"dds" | b"dng" | b"gif"
            | b"heic" | b"heif" | b"ico" | b"jfif" | b"jpeg" | b"jpg" | b"jxl" | b"nef"
            | b"orf" | b"png" | b"psb" | b"psd" | b"raf" | b"raw" | b"rw2" | b"svg" | b"tga"
            | b"tif" | b"tiff" | b"webp" | b"xcf" => Self::Image,

            b"aac" | b"aif" | b"aiff" | b"alac" | b"amr" | b"ape" | b"flac" | b"m4a" | b"m4b"
            | b"mid" | b"midi" | b"mp3" | b"ogg" | b"opus" | b"wav" | b"wma" => Self::Audio,

            b"azw3" | b"csv" | b"doc" | b"docm" | b"docx" | b"epub" | b"md" | b"mobi" | b"odp"
            | b"ods" | b"odt" | b"pdf" | b"pps" | b"ppsx" | b"ppt" | b"pptm" | b"pptx" | b"pst"
            | b"rtf" | b"tex" | b"txt" | b"xls" | b"xlsb" | b"xlsm" | b"xlsx" => Self::Document,

            b"7z" | b"br" | b"bz2" | b"cab" | b"dmg" | b"gz" | b"img" | b"iso" | b"lz4"
            | b"rar" | b"tar" | b"tgz" | b"txz" | b"wim" | b"xz" | b"zip" | b"zst" => Self::Archive,

            b"apk" | b"appx" | b"bat" | b"bin" | b"cmd" | b"com" | b"cpl" | b"deb" | b"dll"
            | b"drv" | b"dylib" | b"efi" | b"exe" | b"jar" | b"msi" | b"msix" | b"msu" | b"ocx"
            | b"rpm" | b"scr" | b"so" | b"sys" => Self::Program,

            b"asm" | b"c" | b"cc" | b"cfg" | b"conf" | b"cpp" | b"cs" | b"css" | b"cxx"
            | b"dart" | b"go" | b"h" | b"hpp" | b"htm" | b"html" | b"ini" | b"ipynb" | b"java"
            | b"js" | b"json" | b"jsx" | b"kt" | b"less" | b"lua" | b"mjs" | b"php" | b"pl"
            | b"ps1" | b"py" | b"r" | b"rb" | b"rs" | b"scss" | b"sh" | b"sql" | b"svelte"
            | b"swift" | b"toml" | b"ts" | b"tsx" | b"vb" | b"vue" | b"xml" | b"yaml" | b"yml"
            | b"zig" => Self::Code,

            _ => Self::Other,
        }
    }
}
