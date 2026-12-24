//! O que os atributos do Windows dizem sobre um item.
//!
//! A lista de uma pasta e a MFT usam os mesmos números, e os dois motores
//! precisam chegar ao mesmo resultado.

use hectare_core::Timestamp;

pub(crate) const DIRECTORY: u32 = 0x10;
#[cfg(windows)]
pub(crate) const SPARSE: u32 = 0x200;
const REPARSE_POINT: u32 = 0x400;
pub(crate) const COMPRESSED: u32 = 0x800;
/// Abrir um arquivo com `OFFLINE` ou `RECALL_ON_DATA_ACCESS` pode baixá-lo da
/// nuvem.
pub(crate) const ONLINE: u32 = 0x1000 | 0x40_0000;
/// `RECALL_ON_OPEN` diz o mesmo, mas só na lista de uma pasta. Na MFT, este
/// número quer dizer que o arquivo tem atributos estendidos.
#[cfg(windows)]
pub(crate) const ONLINE_IN_LIST: u32 = ONLINE | 0x4_0000;

/// Marca dos pontos de reanálise que levam a outro lugar.
const NAME_SURROGATE: u32 = 0x2000_0000;

/// Segundos entre 1601, onde o Windows começa a contar, e 1970.
const EPOCH: i64 = 11_644_473_600;
/// O Windows conta o tempo em centenas de nanossegundos.
const TICKS: i64 = 10_000_000;

/// Link simbólico, junção ou outro volume.
pub(crate) const fn is_link(attributes: u32, reparse_tag: u32) -> bool {
    attributes & REPARSE_POINT != 0 && reparse_tag & NAME_SURROGATE != 0
}

/// Converte uma data do Windows.
pub(crate) fn timestamp(time: i64) -> Option<Timestamp> {
    Timestamp::from_unix(time.div_euclid(TICKS) - EPOCH)
}

#[cfg(all(test, windows))]
mod tests {
    use windows_sys::Win32::Storage::FileSystem as system;

    #[test]
    fn the_numbers_are_the_ones_windows_uses() {
        let online = system::FILE_ATTRIBUTE_OFFLINE
            | system::FILE_ATTRIBUTE_RECALL_ON_OPEN
            | system::FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;
        assert_eq!(super::ONLINE_IN_LIST, online);
        assert_eq!(super::DIRECTORY, system::FILE_ATTRIBUTE_DIRECTORY);
        assert_eq!(super::SPARSE, system::FILE_ATTRIBUTE_SPARSE_FILE);
        assert_eq!(super::REPARSE_POINT, system::FILE_ATTRIBUTE_REPARSE_POINT);
        assert_eq!(super::COMPRESSED, system::FILE_ATTRIBUTE_COMPRESSED);
    }
}
