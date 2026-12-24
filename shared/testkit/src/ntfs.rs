//! Monta bytes do NTFS, para testar quem os interpreta.
//!
//! Não usa o `hectare-ntfs`: se usasse, um engano sobre o formato apareceria
//! igual nos dois lados.

/// Distância entre as marcas de fim de setor.
const STRIDE: usize = 512;
/// Número da gravação, usado nas marcas.
const MARK: [u8; 2] = [0xA5, 0x5A];

/// Monta um registro da MFT, atributo por atributo.
#[derive(Clone, Debug)]
pub struct RecordBuilder {
    size: usize,
    sequence: u16,
    flags: u16,
    base: u64,
    attributes: Vec<u8>,
}

/// Tamanhos de um conteúdo que está fora do registro.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sizes {
    /// Espaço reservado, com os buracos.
    pub allocated: u64,
    /// Tamanho do conteúdo.
    pub logical: u64,
    /// Espaço de verdade, só em arquivos compactados ou esparsos.
    pub compressed: Option<u64>,
    /// Quanto do conteúdo já foi gravado. Sem valor, todo ele.
    pub initialized: Option<u64>,
    /// O arquivo é esparso, e não compactado.
    pub sparse: bool,
}

impl RecordBuilder {
    /// Registro em uso, com `size` bytes e sem atributos.
    #[must_use]
    pub const fn new(size: usize) -> Self {
        Self {
            size,
            sequence: 1,
            flags: 1,
            base: 0,
            attributes: Vec::new(),
        }
    }

    /// Troca a contagem de reaproveitamentos.
    #[must_use]
    pub const fn sequence(mut self, sequence: u16) -> Self {
        self.sequence = sequence;
        self
    }

    /// Marca o registro como pasta.
    #[must_use]
    pub const fn dir(mut self) -> Self {
        self.flags |= 2;
        self
    }

    /// Marca o arquivo como apagado.
    #[must_use]
    pub const fn deleted(mut self) -> Self {
        self.flags &= !1;
        self
    }

    /// Faz do registro uma continuação de outro.
    #[must_use]
    pub const fn extends(mut self, base: u64) -> Self {
        self.base = base;
        self
    }

    /// Acrescenta datas e atributos.
    #[must_use]
    pub fn information(self, modified: i64, attributes: u32) -> Self {
        let mut value = [0; 72];
        value[8..16].copy_from_slice(&modified.to_le_bytes());
        value[32..36].copy_from_slice(&attributes.to_le_bytes());
        self.resident(0x10, "", &value)
    }

    /// Acrescenta um nome. `space` é 1 para nomes longos e 2 para os do DOS.
    #[must_use]
    pub fn file_name(self, parent: u64, name: &[u16], space: u8) -> Self {
        let value = file_name(parent, name, space, None);
        self.resident(0x30, "", &value)
    }

    /// Acrescenta um atributo com o valor dentro do registro.
    #[must_use]
    pub fn resident(mut self, kind: u32, name: &str, value: &[u8]) -> Self {
        let mut bytes = header(24, name, 0);
        let at = bytes.len();
        bytes[16..20].copy_from_slice(&(value.len() as u32).to_le_bytes());
        bytes[20..22].copy_from_slice(&(at as u16).to_le_bytes());
        bytes.extend_from_slice(value);
        self.push(kind, bytes);
        self
    }

    /// Acrescenta um atributo com o valor fora do registro.
    #[must_use]
    pub fn non_resident(
        mut self,
        kind: u32,
        name: &str,
        first_cluster: u64,
        sizes: Sizes,
        runs: &[u8],
    ) -> Self {
        let len = if sizes.compressed.is_some() { 72 } else { 64 };
        let mut bytes = header(len, name, 1);
        let at = bytes.len();
        if let Some(compressed) = sizes.compressed {
            let flag: u16 = if sizes.sparse { 0x8000 } else { 1 };
            bytes[12..14].copy_from_slice(&flag.to_le_bytes());
            bytes[64..72].copy_from_slice(&compressed.to_le_bytes());
        }
        bytes[16..24].copy_from_slice(&first_cluster.to_le_bytes());
        bytes[32..34].copy_from_slice(&(at as u16).to_le_bytes());
        bytes[40..48].copy_from_slice(&sizes.allocated.to_le_bytes());
        bytes[48..56].copy_from_slice(&sizes.logical.to_le_bytes());
        let initialized = sizes.initialized.unwrap_or(sizes.logical);
        bytes[56..64].copy_from_slice(&initialized.to_le_bytes());
        bytes.extend_from_slice(runs);
        self.push(kind, bytes);
        self
    }

    fn push(&mut self, kind: u32, mut bytes: Vec<u8>) {
        bytes.resize(bytes.len().next_multiple_of(8), 0);
        let len = bytes.len() as u32;
        bytes[..4].copy_from_slice(&kind.to_le_bytes());
        bytes[4..8].copy_from_slice(&len.to_le_bytes());
        self.attributes.append(&mut bytes);
    }

    /// Entrega o registro com as marcas de fim de setor, como no disco.
    ///
    /// # Panics
    ///
    /// Se os atributos não couberem.
    #[must_use]
    pub fn build(&self) -> Vec<u8> {
        let blocks = self.size / STRIDE;
        let first = (48 + 2 * (blocks + 1)).next_multiple_of(8);
        let used = first + self.attributes.len() + 8;
        assert!(used <= self.size, "os atributos não cabem no registro");

        let mut bytes = vec![0; self.size];
        bytes[..4].copy_from_slice(b"FILE");
        bytes[4..6].copy_from_slice(&48u16.to_le_bytes());
        bytes[6..8].copy_from_slice(&(blocks as u16 + 1).to_le_bytes());
        bytes[16..18].copy_from_slice(&self.sequence.to_le_bytes());
        bytes[20..22].copy_from_slice(&(first as u16).to_le_bytes());
        bytes[22..24].copy_from_slice(&self.flags.to_le_bytes());
        bytes[24..28].copy_from_slice(&(used as u32).to_le_bytes());
        bytes[28..32].copy_from_slice(&(self.size as u32).to_le_bytes());
        bytes[32..40].copy_from_slice(&self.base.to_le_bytes());
        bytes[first..used - 8].copy_from_slice(&self.attributes);
        bytes[used - 8..used - 4].fill(0xFF);

        bytes[48..50].copy_from_slice(&MARK);
        for block in 0..blocks {
            let end = (block + 1) * STRIDE - 2;
            let original = [bytes[end], bytes[end + 1]];
            bytes[50 + block * 2..][..2].copy_from_slice(&original);
            bytes[end..end + 2].copy_from_slice(&MARK);
        }
        bytes
    }
}

/// Valor de um atributo de nome.
#[must_use]
pub fn file_name(parent: u64, name: &[u16], space: u8, reparse_tag: Option<u32>) -> Vec<u8> {
    let mut value = vec![0; 66];
    value[..8].copy_from_slice(&parent.to_le_bytes());
    if let Some(tag) = reparse_tag {
        value[56..60].copy_from_slice(&0x400u32.to_le_bytes());
        value[60..64].copy_from_slice(&tag.to_le_bytes());
    }
    value[64] = name.len() as u8;
    value[65] = space;
    value.extend(name.iter().flat_map(|unit| unit.to_le_bytes()));
    value
}

/// Lista de trechos, cada um com o primeiro cluster e a quantidade.
#[must_use]
pub fn runs(list: &[(Option<u64>, u64)]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut previous = 0;
    for &(start, clusters) in list {
        let clusters = shortest(clusters as i64);
        let distance = start.map_or_else(Vec::new, |start| {
            let distance = shortest(start as i64 - previous);
            previous = start as i64;
            distance
        });
        bytes.push((distance.len() << 4 | clusters.len()) as u8);
        bytes.extend(clusters);
        bytes.extend(distance);
    }
    bytes.push(0);
    bytes
}

/// Primeiro setor de um volume com setores de 512 bytes.
#[must_use]
pub fn boot_sector(sectors_per_cluster: u8, record_size: i8) -> Vec<u8> {
    let mut sector = vec![0; STRIDE];
    sector[3..11].copy_from_slice(b"NTFS    ");
    sector[11..13].copy_from_slice(&512u16.to_le_bytes());
    sector[13] = sectors_per_cluster;
    sector[40..48].copy_from_slice(&1_000_000u64.to_le_bytes());
    sector[48..56].copy_from_slice(&4u64.to_le_bytes());
    sector[64] = record_size as u8;
    sector
}

/// Cabeçalho de um atributo, já com o nome.
fn header(len: usize, name: &str, non_resident: u8) -> Vec<u8> {
    let mut bytes = vec![0; len];
    let units = name.encode_utf16();
    bytes[8] = non_resident;
    bytes[9] = units.clone().count() as u8;
    bytes[10..12].copy_from_slice(&(len as u16).to_le_bytes());
    bytes.extend(units.flat_map(u16::to_le_bytes));
    bytes
}

/// Um número com o menor número de bytes que preserva o sinal.
fn shortest(value: i64) -> Vec<u8> {
    let bytes = value.to_le_bytes();
    let len = (1..8)
        .find(|len| value << (64 - len * 8) >> (64 - len * 8) == value)
        .unwrap_or(8);
    bytes[..len].to_vec()
}
