//! Quem recebe os itens, na ordem em que a árvore os aceita.

use super::{MftError, pipeline::Marks};
use crate::{
    follow::{Publisher, Target},
    ignored::{Decision, Spot},
    worker::PART_BYTES,
};
use hectare_core::{
    Attributes, Batch, ByteSize, DirId, FileKey, Item, Timestamp, Tree, TreeBuilder,
};

/// Número da pasta por onde a varredura começa.
pub(crate) const FIRST_DIR: u32 = 0;

/// Recebe as pastas e o conteúdo delas.
///
/// As pastas são numeradas pela ordem em que aparecem, a partir de
/// [`FIRST_DIR`]. O conteúdo de uma pasta só vem depois dela.
pub(crate) trait Sink {
    /// Começa a receber o conteúdo de uma pasta, uma vez só para cada uma.
    fn open(&mut self, dir: u32, incomplete: bool) -> Result<(), MftError>;

    /// Recebe uma pasta que está dentro da atual. Devolve o número dela.
    fn dir(&mut self, name: &[u8]) -> Result<u32, MftError>;

    /// Recebe qualquer outro item da pasta atual.
    fn leaf(&mut self, name: &[u8], leaf: &Leaf) -> Result<(), MftError>;

    /// Esquece tudo que recebeu.
    fn restart(&mut self) -> Result<(), MftError>;
}

/// Dados de um item que não é pasta.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Leaf {
    pub(crate) marks: Marks,
    /// Igual em todos os nomes de um arquivo.
    pub(crate) record: u32,
    pub(crate) modified: Option<Timestamp>,
    pub(crate) disk: u64,
    pub(crate) logical: u64,
}

/// Monta a árvore neste processo.
#[derive(Debug)]
pub(crate) struct TreeSink<'a> {
    target: Target<'a>,
    publisher: Publisher<'a>,
    tree: TreeBuilder,
    /// O destino de cada pasta, pelo número.
    dirs: Vec<Folder>,
    /// A pasta atual e o que falta entregar dela.
    batch: Option<Open>,
}

/// O destino do conteúdo de uma pasta.
#[derive(Clone, Copy, Debug)]
enum Folder {
    Shown {
        id: DirId,
        spot: Option<Spot>,
    },
    /// Está em uma pasta ignorada, ou é uma. O que vier dela é descartado.
    Skipped,
}

/// A pasta que está recebendo itens.
#[derive(Debug)]
enum Open {
    Shown {
        id: DirId,
        spot: Option<Spot>,
        batch: Batch,
    },
    Skipped,
}

impl<'a> TreeSink<'a> {
    pub(crate) fn new(target: Target<'a>) -> Result<Self, MftError> {
        let mut tree = TreeBuilder::new(target.shown.as_os_str().as_encoded_bytes())?;
        if target.updatable {
            tree.remember_files();
        }
        Ok(Self {
            target,
            publisher: Publisher::new(target.control),
            dirs: vec![Folder::Shown {
                id: tree.root_dir(),
                spot: target.ignored.start(),
            }],
            tree,
            batch: None,
        })
    }

    pub(super) const fn target(&self) -> Target<'a> {
        self.target
    }

    /// Entrega a árvore. Se nada chegou, ela fica vazia e incompleta.
    pub(crate) fn finish(mut self) -> Result<Tree, MftError> {
        self.close()?;
        Ok(self.tree.finish()?)
    }

    /// Entrega a árvore sem esperar o resto da pasta atual.
    pub(crate) fn finish_early(mut self) -> Result<Tree, MftError> {
        if let Some(Open::Shown { batch, .. }) = &mut self.batch {
            batch.mark_incomplete();
        }
        self.finish()
    }

    fn close(&mut self) -> Result<(), MftError> {
        if let Some(Open::Shown { batch, .. }) = self.batch.take() {
            self.tree.add(&batch)?;
            self.publisher.offer(&mut self.tree);
        }
        Ok(())
    }

    fn push(&mut self, name: &[u8], item: Item) -> Result<(), MftError> {
        let open = self.batch.as_mut().ok_or(MftError::Inconsistent)?;
        let Open::Shown { id, batch, .. } = open else {
            return Ok(());
        };
        batch.push(name, item)?;
        // Uma pasta enorme vai em partes.
        if batch.bytes() >= PART_BYTES {
            batch.mark_continues();
            self.tree.add(batch)?;
            *batch = Batch::new(*id);
            self.publisher.offer(&mut self.tree);
        }
        Ok(())
    }
}

impl Sink for TreeSink<'_> {
    fn open(&mut self, dir: u32, incomplete: bool) -> Result<(), MftError> {
        self.close()?;
        let dir = *self.dirs.get(dir as usize).ok_or(MftError::Inconsistent)?;
        self.batch = Some(match dir {
            Folder::Skipped => Open::Skipped,
            Folder::Shown { id, spot } => {
                let mut batch = Batch::new(id);
                if incomplete {
                    batch.mark_incomplete();
                }
                Open::Shown { id, spot, batch }
            }
        });
        Ok(())
    }

    fn dir(&mut self, name: &[u8]) -> Result<u32, MftError> {
        // Cabe: o distribuidor falha antes de passar de 32 bits.
        let number = self.dirs.len() as u32;
        let open = self.batch.as_ref().ok_or(MftError::Inconsistent)?;
        let &Open::Shown { spot, .. } = open else {
            self.dirs.push(Folder::Skipped);
            return Ok(number);
        };
        let id = self.tree.dir_ids().next()?;
        match self.target.ignored.decide(spot, name) {
            Decision::Skip => {
                self.dirs.push(Folder::Skipped);
                self.push(name, Item::ignored_dir(id))?;
            }
            Decision::Read(spot) => {
                self.dirs.push(Folder::Shown { id, spot });
                self.push(name, Item::dir(id))?;
            }
        }
        Ok(number)
    }

    fn leaf(&mut self, name: &[u8], leaf: &Leaf) -> Result<(), MftError> {
        self.push(name, item(leaf))
    }

    fn restart(&mut self) -> Result<(), MftError> {
        *self = Self::new(self.target)?;
        Ok(())
    }
}

fn item(leaf: &Leaf) -> Item {
    let (disk, logical) = (ByteSize::new(leaf.disk), ByteSize::new(leaf.logical));
    let item = if leaf.marks.has(Marks::LINK) {
        Item::link(disk, logical)
    } else {
        Item::file(disk, logical)
    };
    let item = item
        .with_modified(leaf.modified)
        .with_attributes(Attributes {
            online_only: leaf.marks.has(Marks::ONLINE),
            compressed: leaf.marks.has(Marks::COMPRESSED),
        });
    let key = FileKey(leaf.record.into());
    if leaf.marks.has(Marks::SHARED) {
        item.with_key(key)
    } else {
        item.with_single_key(key)
    }
}
