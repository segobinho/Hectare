//! O que a gravação e a leitura do arquivo têm em comum.

use hectare_core::{ByteSize, EntryKind, Timestamp, Tree};
use std::path::PathBuf;

#[cfg(test)]
mod tests;

/// Começo de todo arquivo. As quebras de linha denunciam um arquivo que passou
/// por um programa que as troca, e o `0x1A` impede que ele seja lido como texto.
pub(crate) const MAGIC: [u8; 8] = *b"HCTR\r\n\x1A\n";

/// Versão do formato. Muda quando um arquivo novo não serve para um programa
/// antigo.
pub(crate) const VERSION: u16 = 1;

/// Itens em cada bloco. A memória usada além da árvore não passa de alguns
/// blocos, em um disco de qualquer tamanho.
pub(crate) const BLOCK_ITEMS: usize = 65_536;
/// Com este tamanho, um bloco termina antes de juntar todos os itens.
pub(crate) const BLOCK_BYTES: usize = 4 << 20;
/// Maior bloco aceito na leitura. Cabe um bloco cheio mais o maior nome.
pub(crate) const MAX_BLOCK: usize = 8 << 20;
/// Maior cabeçalho aceito. O caminho da raiz tem até 2 MiB.
pub(crate) const MAX_HEADER: usize = (2 << 20) + 256;
/// Quantas vezes um bloco pode encolher. Passando disso, ele é gravado sem
/// compactação. Assim, um arquivo pequeno nunca vira uma árvore enorme.
pub(crate) const MAX_RATIO: usize = 64;

/// Maior número de pastas uma dentro da outra. O Windows para em 16 mil, porque
/// o caminho não caberia. Refazer a árvore custa um acesso por nível, e sem este
/// limite um arquivo feito de propósito demoraria horas para abrir.
pub(crate) const MAX_DEPTH: u32 = 32_768;

/// Colunas de um bloco, na ordem em que são gravadas.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Column {
    Marks,
    NameLengths,
    Names,
    Logical,
    Disk,
    Dates,
    Folders,
    Links,
}

pub(crate) const COLUMNS: usize = Column::Links as usize + 1;

/// Marcas de um item. Os dois primeiros bits guardam o tipo.
pub(crate) mod mark {
    pub(crate) const KIND: u8 = 0b11;
    pub(crate) const COMPRESSED: u8 = 1 << 2;
    pub(crate) const ONLINE_ONLY: u8 = 1 << 3;
    pub(crate) const LINKED: u8 = 1 << 4;
    pub(crate) const PARTIAL: u8 = 1 << 5;
    pub(crate) const IGNORED: u8 = 1 << 6;

    /// Marcas que fazem sentido em uma pasta e nos demais itens.
    pub(crate) const FOLDER: u8 = KIND | PARTIAL | IGNORED;
    pub(crate) const LEAF: u8 = KIND | COMPRESSED | ONLINE_ONLY | LINKED;
}

pub(crate) const fn kind_code(kind: EntryKind) -> u8 {
    match kind {
        EntryKind::File => 0,
        EntryKind::Dir => 1,
        EntryKind::Link => 2,
        EntryKind::Other => 3,
    }
}

/// O disco de onde uma leitura veio.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VolumeInfo {
    /// Número que o sistema deu ao disco quando ele foi formatado. Diz se dois
    /// discos com a mesma letra são o mesmo.
    pub id: Option<u64>,
    /// Tamanho e espaço livre, quando a leitura é do disco inteiro.
    pub space: Option<(ByteSize, ByteSize)>,
}

/// O que uma leitura tem além da árvore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Details {
    /// Quando a leitura terminou.
    pub taken: Timestamp,
    /// Disco lido.
    pub volume: VolumeInfo,
}

/// Resumo de uma leitura salva, que pode ser lido sem abrir o resto.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    /// Caminho completo da pasta lida, em bytes, como na raiz da árvore.
    pub root: Vec<u8>,
    /// Data e disco.
    pub details: Details,
    /// Espaço ocupado no disco.
    pub disk: ByteSize,
    /// Tamanho do conteúdo.
    pub logical: ByteSize,
    /// Itens que não são pastas.
    pub files: u32,
    /// Pastas, sem contar a raiz.
    pub dirs: u32,
}

impl Info {
    /// O resumo que uma árvore teria se fosse salva.
    #[must_use]
    pub fn of(tree: &Tree, details: Details) -> Self {
        let root = tree.root();
        Self {
            root: root.name().to_vec(),
            details,
            disk: root.disk(),
            logical: root.logical(),
            files: root.file_count(),
            dirs: root.dir_count(),
        }
    }

    /// O caminho da pasta lida, para o sistema abrir. Um nome que não é texto
    /// válido só tem como ser guardado fora do Windows.
    #[must_use]
    pub fn path(&self) -> PathBuf {
        #[cfg(unix)]
        let path: &std::ffi::OsStr = std::os::unix::ffi::OsStrExt::from_bytes(&self.root);
        #[cfg(not(unix))]
        let path = String::from_utf8_lossy(&self.root).into_owned();
        path.into()
    }

    /// Indica se as duas leituras são da mesma pasta.
    ///
    /// No Windows, `C:\Users` e `c:\users` são a mesma.
    #[must_use]
    pub fn is_same_place(&self, other: &Self) -> bool {
        self.root == other.root
            || (is_windows_path(&self.root) && lower(&self.root) == lower(&other.root))
    }

    /// Indica se o disco é outro, mesmo com o caminho igual. Sem o número de um
    /// dos dois, não dá para saber.
    #[must_use]
    pub fn is_other_disk(&self, other: &Self) -> bool {
        let (a, b) = (self.details.volume.id, other.details.volume.id);
        a.zip(b).is_some_and(|(a, b)| a != b)
    }
}

/// Indica se o caminho é do Windows, onde maiúsculas não diferenciam nomes.
pub(crate) fn is_windows_path(root: &[u8]) -> bool {
    matches!(root, [letter, b':', ..] if letter.is_ascii_alphabetic()) || root.starts_with(b"\\\\")
}

/// Um nome sem diferença entre maiúsculas e minúsculas.
pub(crate) fn lower(name: &[u8]) -> Vec<u8> {
    match str::from_utf8(name) {
        Ok(name) => name.to_lowercase().into_bytes(),
        Err(_) => name.to_ascii_lowercase(),
    }
}

/// Grava um número com 7 bits por byte. O bit mais alto avisa que há mais.
pub(crate) fn put(output: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        output.push(value as u8 | 0x80);
        value >>= 7;
    }
    output.push(value as u8);
}

/// Lê um número gravado por [`put`]. Devolve `None` se faltar um pedaço ou se
/// ele não couber em 64 bits.
pub(crate) fn take(input: &mut &[u8]) -> Option<u64> {
    let mut value = 0;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = input.split_first()?;
        *input = rest;
        let bits = u64::from(byte & 0x7F);
        if bits << shift >> shift != bits {
            return None;
        }
        value |= bits << shift;
        if byte & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

/// Guarda a diferença entre dois números de forma que as pequenas, para mais ou
/// para menos, ocupem pouco. Vale para quaisquer dois números de 64 bits.
pub(crate) const fn difference(value: u64, base: u64) -> u64 {
    let signed = value.wrapping_sub(base) as i64;
    ((signed << 1) ^ (signed >> 63)) as u64
}

/// Desfaz [`difference`].
pub(crate) const fn restore(stored: u64, base: u64) -> u64 {
    let signed = (stored >> 1) ^ (stored & 1).wrapping_neg();
    base.wrapping_add(signed)
}

/// O espaço que um arquivo costuma ocupar: o conteúdo arredondado para 4 KB.
/// Só a diferença para ele é gravada, e ela quase sempre é zero.
pub(crate) const fn usual_disk(logical: u64) -> u64 {
    logical.wrapping_add(4095) & !4095
}
