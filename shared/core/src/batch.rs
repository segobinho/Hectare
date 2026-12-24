//! Lote com o conteúdo de uma pasta, do jeito que a varredura entrega.

use crate::{
    ByteSize, DirId, TreeError,
    names::NameArena,
    node::{EntryKind, Timestamp},
};

/// Identidade de um arquivo no disco, igual em todos os nomes dele.
///
/// O valor não tem significado para a árvore. Quem varre escolhe como montar,
/// por exemplo com o volume e o número do arquivo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FileKey(pub u128);

/// Dados de um item, sem o nome.
#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub(crate) content: Content,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Content {
    Dir(DirId),
    Leaf {
        kind: EntryKind,
        disk: ByteSize,
        logical: ByteSize,
        modified: Option<Timestamp>,
        key: Option<FileKey>,
    },
}

impl Item {
    /// Uma pasta, com o número pedido a [`DirIds`](crate::DirIds).
    ///
    /// Os tamanhos dela são a soma do conteúdo.
    #[must_use]
    pub const fn dir(id: DirId) -> Self {
        Self {
            content: Content::Dir(id),
        }
    }

    /// Um arquivo comum.
    #[must_use]
    pub const fn file(disk: ByteSize, logical: ByteSize) -> Self {
        Self::leaf(EntryKind::File, disk, logical)
    }

    /// Um link simbólico ou uma junção.
    #[must_use]
    pub const fn link(disk: ByteSize, logical: ByteSize) -> Self {
        Self::leaf(EntryKind::Link, disk, logical)
    }

    /// Um dispositivo, soquete ou outro item especial, sem tamanho.
    #[must_use]
    pub const fn other() -> Self {
        Self::leaf(EntryKind::Other, ByteSize::ZERO, ByteSize::ZERO)
    }

    const fn leaf(kind: EntryKind, disk: ByteSize, logical: ByteSize) -> Self {
        Self {
            content: Content::Leaf {
                kind,
                disk,
                logical,
                modified: None,
                key: None,
            },
        }
    }

    /// Informa a data de modificação. Em pastas não tem efeito, porque a data
    /// delas é a mais recente do conteúdo.
    #[must_use]
    pub const fn with_modified(mut self, time: Option<Timestamp>) -> Self {
        if let Content::Leaf { modified, .. } = &mut self.content {
            *modified = time;
        }
        self
    }

    /// Informa a identidade de um arquivo com mais de um nome, para que ele
    /// seja contado uma vez só. Em pastas não tem efeito.
    #[must_use]
    pub const fn with_key(mut self, file: FileKey) -> Self {
        if let Content::Leaf { key, .. } = &mut self.content {
            *key = Some(file);
        }
        self
    }
}

/// Todo o conteúdo de uma pasta.
///
/// Os nomes ficam juntos em um vetor só, sem alocar memória para cada item.
#[derive(Clone, Debug)]
pub struct Batch {
    pub(crate) dir: DirId,
    pub(crate) names: NameArena,
    pub(crate) items: Vec<(u32, Item)>,
    pub(crate) incomplete: bool,
}

impl Batch {
    /// Começa o lote da pasta `dir`.
    #[must_use]
    pub fn new(dir: DirId) -> Self {
        Self {
            dir,
            names: NameArena::default(),
            items: Vec::new(),
            incomplete: false,
        }
    }

    /// Acrescenta um item. O nome vai em bytes, sem conversão.
    ///
    /// # Errors
    ///
    /// Recusa nome vazio ou longo demais, e lote com nomes acima de 4 GiB.
    pub fn push(&mut self, name: &[u8], item: Item) -> Result<(), TreeError> {
        if name.is_empty() {
            return Err(TreeError::EmptyName);
        }
        let position = self.names.push(name)?;
        self.items.push((position, item));
        Ok(())
    }

    /// Avisa que parte da pasta não pôde ser lida.
    pub fn mark_incomplete(&mut self) {
        self.incomplete = true;
    }
}
