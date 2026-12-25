//! Quem recebe os itens, na ordem em que a árvore os aceita.

use super::{MftError, pipeline::Marks};
use crate::worker::PART_BYTES;
use hectare_core::{
    Attributes, Batch, ByteSize, DirId, FileKey, Item, Timestamp, Tree, TreeBuilder,
};
use std::path::Path;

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
    shown: &'a Path,
    tree: TreeBuilder,
    /// Identificação de cada pasta na árvore, pelo número.
    dirs: Vec<DirId>,
    /// A pasta atual e o que falta entregar dela.
    batch: Option<(DirId, Batch)>,
}

impl<'a> TreeSink<'a> {
    /// `shown` é o caminho que aparece como raiz.
    pub(crate) fn new(shown: &'a Path) -> Result<Self, MftError> {
        let tree = TreeBuilder::new(shown.as_os_str().as_encoded_bytes())?;
        Ok(Self {
            shown,
            dirs: vec![tree.root_dir()],
            tree,
            batch: None,
        })
    }

    /// Entrega a árvore. Se nada chegou, ela fica vazia e incompleta.
    pub(crate) fn finish(mut self) -> Result<Tree, MftError> {
        self.close()?;
        Ok(self.tree.finish()?)
    }

    /// Entrega a árvore sem esperar o resto da pasta atual.
    pub(crate) fn finish_early(mut self) -> Result<Tree, MftError> {
        if let Some((_, batch)) = &mut self.batch {
            batch.mark_incomplete();
        }
        self.finish()
    }

    fn close(&mut self) -> Result<(), MftError> {
        if let Some((_, batch)) = self.batch.take() {
            self.tree.add(&batch)?;
        }
        Ok(())
    }

    fn push(&mut self, name: &[u8], item: Item) -> Result<(), MftError> {
        let (dir, batch) = self.batch.as_mut().ok_or(MftError::Inconsistent)?;
        batch.push(name, item)?;
        // Uma pasta enorme vai em partes.
        if batch.bytes() >= PART_BYTES {
            batch.mark_continues();
            self.tree.add(batch)?;
            *batch = Batch::new(*dir);
        }
        Ok(())
    }
}

impl Sink for TreeSink<'_> {
    fn open(&mut self, dir: u32, incomplete: bool) -> Result<(), MftError> {
        self.close()?;
        let dir = *self.dirs.get(dir as usize).ok_or(MftError::Inconsistent)?;
        let mut batch = Batch::new(dir);
        if incomplete {
            batch.mark_incomplete();
        }
        self.batch = Some((dir, batch));
        Ok(())
    }

    fn dir(&mut self, name: &[u8]) -> Result<u32, MftError> {
        // Cabe: o distribuidor falha antes de passar de 32 bits.
        let number = self.dirs.len() as u32;
        let id = self.tree.dir_ids().next()?;
        self.dirs.push(id);
        self.push(name, Item::dir(id))?;
        Ok(number)
    }

    fn leaf(&mut self, name: &[u8], leaf: &Leaf) -> Result<(), MftError> {
        self.push(name, item(leaf))
    }

    fn restart(&mut self) -> Result<(), MftError> {
        *self = Self::new(self.shown)?;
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
    if leaf.marks.has(Marks::SHARED) {
        item.with_key(FileKey(leaf.record.into()))
    } else {
        item
    }
}
