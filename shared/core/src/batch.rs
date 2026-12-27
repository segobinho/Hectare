//! Lote com o conteúdo de uma pasta, do jeito que a varredura entrega.

use crate::{
    ByteSize, DirId, TreeError,
    names::NameArena,
    node::{Attributes, EntryKind, Timestamp},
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
    Dir {
        id: DirId,
        reading: DirReading,
    },
    Leaf {
        kind: EntryKind,
        disk: ByteSize,
        logical: ByteSize,
        modified: Option<Timestamp>,
        key: Option<Key>,
        attributes: Attributes,
    },
}

/// De onde vem o conteúdo de uma pasta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DirReading {
    /// De um lote.
    Batch,
    /// Fica de fora a pedido.
    Ignored,
    /// Da árvore que está sendo atualizada.
    Same,
}

/// O que se sabe sobre os outros nomes de um arquivo.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Key {
    /// Há outros nomes.
    Shared(FileKey),
    /// O sistema não disse se há outros nomes.
    Unsure(FileKey),
    /// Não há outros nomes por enquanto.
    Single(FileKey),
}

impl Item {
    /// Uma pasta, com o número pedido a [`DirIds`](crate::DirIds).
    ///
    /// Os tamanhos dela são a soma do conteúdo.
    #[must_use]
    pub const fn dir(id: DirId) -> Self {
        Self::any_dir(id, DirReading::Batch)
    }

    /// Uma pasta que fica de fora da leitura a pedido.
    ///
    /// Ela aparece vazia e sem tamanho, e isso não torna as de cima
    /// incompletas. Nenhum lote pode ser entregue para ela.
    #[must_use]
    pub const fn ignored_dir(id: DirId) -> Self {
        Self::any_dir(id, DirReading::Ignored)
    }

    /// Uma pasta que a árvore pode já ter, em um [`Patch`](crate::Patch).
    ///
    /// O que está dentro dela continua como está, a menos que um lote traga o
    /// conteúdo atual. Se a árvore não a tinha e nenhum lote vier, ela fica
    /// como não lida.
    #[must_use]
    pub const fn same_dir(id: DirId) -> Self {
        Self::any_dir(id, DirReading::Same)
    }

    const fn any_dir(id: DirId, reading: DirReading) -> Self {
        Self {
            content: Content::Dir { id, reading },
        }
    }

    /// Um arquivo comum.
    #[must_use]
    pub const fn file(disk: ByteSize, logical: ByteSize) -> Self {
        Self::leaf(EntryKind::File, disk, logical)
    }

    /// Um link simbólico, uma junção ou um ponto de montagem de outro volume.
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
                attributes: Attributes {
                    online_only: false,
                    compressed: false,
                },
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
            *key = Some(Key::Shared(file));
        }
        self
    }

    /// Informa a identidade de um arquivo que talvez tenha mais de um nome.
    ///
    /// A árvore procura as repetições depois de receber tudo. Isso custa 8
    /// bytes por item durante a construção, ou 16 se a identidade passar de 64
    /// bits. A identidade zero é ignorada. Em pastas não tem efeito.
    #[must_use]
    pub const fn with_unsure_key(mut self, file: FileKey) -> Self {
        if let Content::Leaf { key, .. } = &mut self.content {
            *key = Some(Key::Unsure(file));
        }
        self
    }

    /// Informa a identidade de um arquivo que, por enquanto, tem um nome só.
    ///
    /// Só faz diferença depois de [`TreeBuilder::remember_files`], para o caso
    /// de outro nome surgir. A identidade zero é ignorada. Em pastas não tem
    /// efeito.
    ///
    /// [`TreeBuilder::remember_files`]: crate::TreeBuilder::remember_files
    #[must_use]
    pub const fn with_single_key(mut self, file: FileKey) -> Self {
        if let Content::Leaf { key, .. } = &mut self.content {
            *key = Some(Key::Single(file));
        }
        self
    }

    /// Informa o que o arquivo tem de especial. Em pastas não tem efeito.
    #[must_use]
    pub const fn with_attributes(mut self, special: Attributes) -> Self {
        if let Content::Leaf { attributes, .. } = &mut self.content {
            *attributes = special;
        }
        self
    }
}

/// O conteúdo de uma pasta, inteiro ou em partes.
///
/// Os nomes ficam juntos em um vetor só, sem alocar memória para cada item.
#[derive(Clone, Debug)]
pub struct Batch {
    pub(crate) dir: DirId,
    pub(crate) names: NameArena,
    pub(crate) items: Vec<(u32, Item)>,
    pub(crate) incomplete: bool,
    pub(crate) continues: bool,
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
            continues: false,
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

    /// Avisa que a mesma pasta continua no próximo lote.
    ///
    /// Serve para entregar uma pasta enorme sem guardá-la inteira na memória.
    /// Até a última parte chegar, a árvore só aceita lotes dessa pasta.
    pub fn mark_continues(&mut self) {
        self.continues = true;
    }

    /// Indica se o lote não tem itens.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Bytes ocupados pelos itens e nomes. A memória reservada chega, no
    /// máximo, ao dobro.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.names.len() + self.items.len() * size_of::<(u32, Item)>()
    }
}
