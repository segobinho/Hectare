//! Árvores pequenas, escritas como listas dentro de listas.

use hectare_core::{Batch, ByteSize, DirId, Item, Timestamp, Tree, TreeBuilder, TreeError};
use proptest::{collection::vec, prelude::*};

/// Um item, com o que houver dentro dele.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Nested {
    /// Um arquivo, com o mesmo tamanho no disco e no conteúdo.
    File {
        /// Nome.
        name: String,
        /// Tamanho em bytes.
        size: u64,
        /// Segundos desde 1970, com zero para "sem data".
        modified: u32,
    },
    /// Uma pasta.
    Dir {
        /// Nome.
        name: String,
        /// Conteúdo.
        items: Vec<Self>,
    },
}

/// Cria um arquivo sem data.
#[must_use]
pub fn file(name: &str, size: u64) -> Nested {
    Nested::File {
        name: name.to_owned(),
        size,
        modified: 0,
    }
}

/// Cria uma pasta.
#[must_use]
pub fn dir(name: &str, items: Vec<Nested>) -> Nested {
    Nested::Dir {
        name: name.to_owned(),
        items,
    }
}

/// Monta a árvore com `items` na raiz.
///
/// # Errors
///
/// Os mesmos do [`TreeBuilder`].
pub fn tree(items: &[Nested]) -> Result<Tree, TreeError> {
    tree_at(b"/", items)
}

/// Como [`tree`], para uma pasta com o caminho `root`.
///
/// # Errors
///
/// Os mesmos do [`TreeBuilder`].
pub fn tree_at(root: &[u8], items: &[Nested]) -> Result<Tree, TreeError> {
    let mut builder = TreeBuilder::new(root)?;
    let ids = builder.dir_ids();
    let mut pending: Vec<(DirId, &[Nested])> = vec![(builder.root_dir(), items)];
    while let Some((dir, items)) = pending.pop() {
        let mut batch = Batch::new(dir);
        for item in items {
            match item {
                Nested::File {
                    name,
                    size,
                    modified,
                } => {
                    let size = ByteSize::new(*size);
                    let modified = Timestamp::from_unix(i64::from(*modified));
                    let file = Item::file(size, size).with_modified(modified);
                    batch.push(name.as_bytes(), file)?;
                }
                Nested::Dir { name, items } => {
                    let id = ids.next()?;
                    batch.push(name.as_bytes(), Item::dir(id))?;
                    pending.push((id, items));
                }
            }
        }
        builder.add(&batch)?;
    }
    builder.finish()
}

/// Sorteia o conteúdo de uma raiz, com até 6 níveis de pastas.
///
/// Os tamanhos vão de zero a 2^48, com muitos pequenos e poucos enormes.
pub fn items() -> impl Strategy<Value = Vec<Nested>> {
    let extension = prop::sample::select(&["mp4", "jpg", "rs", "zip", "xyz"][..]);
    let size = (any::<u64>(), 16..64_u32).prop_map(|(value, shift)| value >> shift);
    let leaf =
        (extension, size, any::<u32>()).prop_map(|(extension, size, modified)| Nested::File {
            name: format!("a.{extension}"),
            size,
            modified,
        });
    let item = leaf.prop_recursive(6, 200, 12, |inner| {
        vec(inner, 0..12).prop_map(|items| dir("pasta", items))
    });
    vec(item, 0..20)
}
