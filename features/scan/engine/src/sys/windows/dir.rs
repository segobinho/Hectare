//! Lê pastas com `FileIdExtdDirectoryInfo`.
//!
//! Esta lista traz o espaço alocado e a identidade de cada arquivo. A versão
//! mais conhecida, `FileIdBothDirectoryInfo`, também traz o nome curto, no
//! formato 8.3, e saiu dez vezes mais lenta nos testes.

use super::{
    calls::{self, Buffer},
    entry::{Entry, entries},
};
use crate::{
    Estimates,
    sys::{DirReader, Found, Leaf, LeafKind, Links, Size, Visit, wtf8},
};
use hectare_core::{Attributes, FileKey};
use std::{
    fs::{File, OpenOptions},
    io,
    ops::ControlFlow,
    os::windows::fs::OpenOptionsExt,
    path::Path,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_COMPRESSED, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_OFFLINE,
    FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SPARSE_FILE, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, SYNCHRONIZE,
};

#[cfg(test)]
mod tests;

/// Abrir um arquivo com uma destas marcas pode baixá-lo da nuvem.
const ONLINE: u32 =
    FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN;

/// Marca dos pontos de reanálise que levam a outro lugar.
const NAME_SURROGATE: u32 = 0x2000_0000;

/// Lê pastas de NTFS e ReFS.
#[derive(Debug)]
pub(crate) struct NativeReader(());

impl NativeReader {
    /// Prepara a leitura do volume em que `root` está. Devolve `None` se ele
    /// não oferecer o que é preciso.
    pub(crate) fn new(root: &Path) -> Option<Self> {
        let dir = open_dir(root).ok()?;
        let system = calls::file_system_of(&dir).ok()?;
        if system != "NTFS" && system != "ReFS" {
            return None;
        }
        // Um disco de rede pode dizer que é NTFS e recusar a lista.
        calls::list(&dir, &mut ListBuffer::default().list).ok()?;
        Some(Self(()))
    }
}

/// O que cada thread reaproveita.
pub(crate) struct ListBuffer {
    list: Box<Buffer>,
    name: Vec<u8>,
}

impl Default for ListBuffer {
    fn default() -> Self {
        Self {
            list: Box::new(Buffer([0; _])),
            name: Vec::new(),
        }
    }
}

impl DirReader for NativeReader {
    type Buffer = ListBuffer;

    fn read(&self, dir: &Path, buffer: &mut ListBuffer, visit: &mut Visit<'_>) -> io::Result<()> {
        let file = open_dir(dir)?;
        let mut more = calls::list(&file, &mut buffer.list)?;
        while more {
            for entry in entries(&buffer.list.0) {
                let next = match &entry {
                    Ok(entry) if entry.is_dots() => continue,
                    Ok(entry) => {
                        wtf8::encode(entry.name(), &mut buffer.name);
                        report(dir, entry, &buffer.name, visit)
                    }
                    Err(_) => ControlFlow::Continue(()),
                };
                if next.is_break() {
                    return Ok(());
                }
                if let Err(error) = entry {
                    _ = visit(Found::Problem { name: None, error });
                    return Ok(());
                }
            }
            more = match calls::list(&file, &mut buffer.list) {
                Ok(more) => more,
                Err(error) => {
                    _ = visit(Found::Problem { name: None, error });
                    false
                }
            };
        }
        Ok(())
    }

    fn exact_size(&self, path: &Path) -> Option<io::Result<Size>> {
        Some(size_of_file(path))
    }

    fn estimates(&self) -> Estimates {
        Estimates::default()
    }
}

/// Entrega um item, com o tamanho corrigido quando a lista não basta.
fn report(dir: &Path, entry: &Entry<'_>, name: &[u8], visit: &mut Visit<'_>) -> ControlFlow<()> {
    let has = |flags: u32| entry.attributes & flags != 0;
    let is_dir = has(FILE_ATTRIBUTE_DIRECTORY);
    let is_link = has(FILE_ATTRIBUTE_REPARSE_POINT) && entry.reparse_tag & NAME_SURROGATE != 0;
    if is_dir && !is_link {
        return visit(Found::Dir { name });
    }
    let mut leaf = Leaf {
        kind: if is_link {
            LeafKind::Link
        } else {
            LeafKind::File
        },
        size: Size {
            disk: entry.allocated,
            logical: entry.logical,
        },
        modified: entry.modified,
        links: Links::Unsure(FileKey(entry.id)),
        attributes: Attributes {
            online_only: has(ONLINE),
            compressed: has(FILE_ATTRIBUTE_COMPRESSED),
        },
    };
    // Em dois casos a lista erra o espaço, e só o próprio arquivo sabe. Um
    // arquivo com conteúdo e sem espaço nenhum pode ter sido compactado pelo
    // Windows por fora do NTFS (WOF). E, nos esparsos, a lista pode mostrar o
    // espaço de quando o arquivo foi criado.
    let sparse = has(FILE_ATTRIBUTE_SPARSE_FILE);
    let unsure = entry.logical > 0 && (entry.allocated == 0 || sparse);
    if unsure && !is_link && !has(ONLINE) {
        match size_of_file(&dir.join(crate::sys::os_string(name))) {
            Ok(size) => {
                leaf.size = size;
                // Um arquivo compactado pelo NTFS pode não ocupar nada mesmo.
                leaf.attributes.compressed |= size.disk > 0 && !sparse;
            }
            Err(error) => {
                let name = Some(name);
                visit(Found::Problem { name, error })?;
            }
        }
    }
    visit(Found::Leaf { name, leaf })
}

fn open_dir(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(FILE_LIST_DIRECTORY | SYNCHRONIZE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
}

/// Pergunta o tamanho ao próprio arquivo, sem ler o conteúdo.
fn size_of_file(path: &Path) -> io::Result<Size> {
    let file = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let (disk, logical) = calls::sizes(&file)?;
    let size = |bytes: i64| u64::try_from(bytes).map_err(io::Error::other);
    Ok(Size {
        disk: size(disk)?,
        logical: size(logical)?,
    })
}
