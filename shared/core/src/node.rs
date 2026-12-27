//! O que a árvore guarda para cada item e para cada pasta.

use crate::ext::ExtId;
use std::time::SystemTime;

/// Posição de um item na árvore.
///
/// Vale para a árvore que o devolveu e para as edições dela.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub(crate) u32);

impl NodeId {
    pub(crate) const ROOT: Self = Self(0);

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

/// Número de uma pasta, distribuído por [`DirIds`](crate::DirIds).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DirId(pub(crate) u32);

impl DirId {
    pub(crate) const ROOT: Self = Self(0);

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

/// Tipo de um item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EntryKind {
    /// Arquivo comum.
    File,
    /// Pasta.
    Dir,
    /// Link simbólico, junção ou ponto de montagem de outro volume. Nunca é
    /// seguido.
    Link,
    /// Dispositivo, soquete e outros itens especiais.
    Other,
}

/// O que um arquivo tem de especial.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Attributes {
    /// O conteúdo está só na nuvem, e abrir o arquivo faria o download.
    pub online_only: bool,
    /// O sistema guarda o arquivo compactado.
    pub compressed: bool,
}

/// Momento em segundos desde 1970, de 1 segundo depois do início até 2106.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(u32);

impl Timestamp {
    /// O momento atual.
    #[must_use]
    pub fn now() -> Self {
        let elapsed = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        // Um relógio sem sentido só muda as idades mostradas.
        let seconds = elapsed.map_or(0, |time| time.as_secs());
        let seconds = i64::try_from(seconds).ok();
        seconds.and_then(Self::from_unix).unwrap_or(Self::LAST)
    }

    /// O último momento que cabe.
    pub const LAST: Self = Self(u32::MAX);

    /// Cria um momento. Devolve `None` fora do intervalo que cabe em 32 bits.
    ///
    /// O próprio início de 1970 também devolve `None`, porque alguns sistemas
    /// o usam para dizer que não há data.
    #[must_use]
    pub fn from_unix(seconds: i64) -> Option<Self> {
        u32::try_from(seconds).ok().and_then(Self::from_raw)
    }

    /// Segundos desde 1970.
    #[must_use]
    pub fn unix(self) -> i64 {
        i64::from(self.0)
    }

    /// Na árvore, zero significa "sem data".
    pub(crate) const fn from_raw(raw: u32) -> Option<Self> {
        if raw == 0 { None } else { Some(Self(raw)) }
    }

    pub(crate) fn raw(value: Option<Self>) -> u32 {
        value.map_or(0, |time| time.0)
    }
}

/// Marcas de um item. Os dois primeiros bits guardam o tipo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Flags(u16);

impl Flags {
    const KIND: u16 = 0b11;
    /// Esta pasta não foi lida por completo.
    pub(crate) const PARTIAL: Self = Self(1 << 2);
    /// Alguma pasta abaixo desta não foi lida por completo.
    pub(crate) const PARTIAL_BELOW: Self = Self(1 << 3);
    /// O tamanho já foi contado em outro nome do mesmo arquivo.
    pub(crate) const SHARED: Self = Self(1 << 4);
    /// O item saiu da árvore, e a posição dele está vazia.
    pub(crate) const REMOVED: Self = Self(1 << 5);
    /// A pasta ficou de fora da leitura a pedido.
    pub(crate) const IGNORED: Self = Self(1 << 8);
    /// Soma dos itens que um resumo deixou de fora.
    pub(crate) const LEFT_OUT: Self = Self(1 << 9);
    /// O arquivo tem outros nomes na árvore.
    pub(crate) const LINKED: Self = Self(1 << 10);
    /// A pasta continua a mesma, em um conteúdo novo da pasta de cima.
    pub(crate) const SAME: Self = Self(1 << 11);
    const ONLINE_ONLY: Self = Self(1 << 6);
    const COMPRESSED: Self = Self(1 << 7);

    pub(crate) const fn new(kind: EntryKind) -> Self {
        Self(match kind {
            EntryKind::File => 0,
            EntryKind::Dir => 1,
            EntryKind::Link => 2,
            EntryKind::Other => 3,
        })
    }

    pub(crate) const fn kind(self) -> EntryKind {
        match self.0 & Self::KIND {
            0 => EntryKind::File,
            1 => EntryKind::Dir,
            2 => EntryKind::Link,
            _ => EntryKind::Other,
        }
    }

    pub(crate) const fn attributes(self) -> Attributes {
        Attributes {
            online_only: self.has(Self::ONLINE_ONLY),
            compressed: self.has(Self::COMPRESSED),
        }
    }

    pub(crate) const fn set_attributes(&mut self, attributes: Attributes) {
        self.set(Self::ONLINE_ONLY, attributes.online_only);
        self.set(Self::COMPRESSED, attributes.compressed);
    }

    pub(crate) const fn has(self, flag: Self) -> bool {
        self.0 & flag.0 != 0
    }

    pub(crate) const fn set(&mut self, flag: Self, on: bool) {
        if on {
            self.0 |= flag.0;
        } else {
            self.0 &= !flag.0;
        }
    }
}

/// Um item. Nas pastas, os tamanhos são os totais calculados por
/// [`aggregate`](crate::aggregate).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Node {
    pub(crate) disk: u64,
    pub(crate) logical: u64,
    /// Na raiz, aponta para ela mesma.
    pub(crate) parent: NodeId,
    /// Posição do nome em [`NamePages`](crate::names::NamePages).
    pub(crate) name: u32,
    /// Número da pasta, ou data nos demais itens. [`Node::dir`] e
    /// [`Node::modified_raw`] escolhem a leitura certa.
    extra: u32,
    pub(crate) ext: ExtId,
    pub(crate) flags: Flags,
}

// Um byte a mais por item custaria 10 MB em uma árvore de 10 milhões.
const _: () = assert!(size_of::<Node>() == 32);

impl Node {
    pub(crate) const fn new_dir(parent: NodeId, name: u32, dir: DirId) -> Self {
        Self {
            disk: 0,
            logical: 0,
            parent,
            name,
            extra: dir.0,
            ext: ExtId::NONE,
            flags: Flags::new(EntryKind::Dir),
        }
    }

    pub(crate) fn new_leaf(
        parent: NodeId,
        name: u32,
        kind: EntryKind,
        sizes: (u64, u64),
        modified: Option<Timestamp>,
        ext: ExtId,
    ) -> Self {
        debug_assert!(kind != EntryKind::Dir);
        Self {
            disk: sizes.0,
            logical: sizes.1,
            parent,
            name,
            extra: Timestamp::raw(modified),
            ext,
            flags: Flags::new(kind),
        }
    }

    /// O mesmo item, com outro número de pasta.
    pub(crate) const fn with_dir(self, dir: DirId) -> Self {
        Self {
            extra: dir.0,
            ..self
        }
    }

    pub(crate) const fn is_removed(&self) -> bool {
        self.flags.has(Flags::REMOVED)
    }

    /// Número da pasta, ou `None` se o item não for uma pasta.
    pub(crate) const fn dir(&self) -> Option<DirId> {
        match self.flags.kind() {
            EntryKind::Dir => Some(DirId(self.extra)),
            _ => None,
        }
    }

    /// Data de um item que não é pasta, com zero para "sem data".
    pub(crate) const fn modified_raw(&self) -> u32 {
        self.extra
    }
}

/// O que só as pastas têm.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DirInfo {
    /// Item da pasta, ou [`DirInfo::NOTHING`] se o número está sem uso.
    node: u32,
    /// Primeiro filho, ou [`DirInfo::NOTHING`] se a pasta não foi lida.
    first: u32,
    count: u32,
    pub(crate) files: u32,
    pub(crate) dirs: u32,
    pub(crate) newest: u32,
}

const _: () = assert!(size_of::<DirInfo>() <= 32);

impl DirInfo {
    /// Nunca é uma posição válida, porque a árvore para antes dela.
    const NOTHING: u32 = u32::MAX;

    /// Número de pasta que nenhum item usa.
    pub(crate) const VACANT: Self = Self::unread_at(Self::NOTHING);

    /// Pasta conhecida, mas ainda não lida.
    pub(crate) const fn unread(node: NodeId) -> Self {
        Self::unread_at(node.0)
    }

    const fn unread_at(node: u32) -> Self {
        Self {
            node,
            first: Self::NOTHING,
            count: 0,
            files: 0,
            dirs: 0,
            newest: 0,
        }
    }

    pub(crate) const fn node(&self) -> Option<NodeId> {
        if self.node == Self::NOTHING {
            None
        } else {
            Some(NodeId(self.node))
        }
    }

    pub(crate) const fn is_read(&self) -> bool {
        self.first != Self::NOTHING
    }

    pub(crate) const fn set_children(&mut self, first: u32, count: u32) {
        self.first = first;
        self.count = count;
    }

    /// Acrescenta filhos logo depois dos que já existem.
    pub(crate) const fn extend_children(&mut self, count: u32) {
        self.count += count;
    }

    /// Posições dos filhos. É vazio se a pasta não foi lida.
    pub(crate) const fn children(&self) -> std::ops::Range<u32> {
        if self.is_read() {
            // Não estoura: o trecho existe no vetor, cujo tamanho cabe em 32 bits.
            self.first..self.first + self.count
        } else {
            0..0
        }
    }
}
