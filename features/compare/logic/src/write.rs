//! Grava uma árvore em um arquivo.

use crate::format::{
    BLOCK_BYTES, BLOCK_ITEMS, COLUMNS, Column, Details, Info, MAGIC, MAX_DEPTH, MAX_RATIO, VERSION,
    VolumeInfo, difference, kind_code, mark, put, usual_disk,
};
use flate2::{Compression, write::DeflateEncoder};
use hectare_core::{Completeness, Entry, EntryKind, NodeId, Timestamp, Tree};
use std::{
    collections::{HashMap, VecDeque},
    io::{self, Write},
};

/// Grava `tree` em `output`, sem perder nada que a árvore mostra.
///
/// # Errors
///
/// Os da escrita em `output`. Também recusa uma árvore com mais de 32 mil pastas
/// uma dentro da outra.
pub fn write(tree: &Tree, details: Details, output: &mut impl Write) -> io::Result<()> {
    output.write_all(&MAGIC)?;
    output.write_all(&VERSION.to_le_bytes())?;
    let header = header(tree, details);
    output.write_all(&(header.len() as u32).to_le_bytes())?;
    output.write_all(&crc32fast::hash(&header).to_le_bytes())?;
    output.write_all(&header)?;

    let links = links(tree);
    let mut block = Block::default();
    // As pastas vão em ordem de nível. A leitura faz a mesma fila, e por isso
    // nenhum item precisa dizer em que pasta está.
    let mut folders = VecDeque::from([(tree.root().id(), 0)]);
    while let Some((folder, depth)) = folders.pop_front() {
        block.last_date = 0;
        for entry in tree.children(folder) {
            block.push(tree, &entry, links.get(&entry.id()).copied());
            if entry.kind() == EntryKind::Dir {
                if depth >= MAX_DEPTH {
                    let problem = "há pastas demais uma dentro da outra";
                    return Err(io::Error::new(io::ErrorKind::InvalidInput, problem));
                }
                folders.push_back((entry.id(), depth + 1));
            }
            if block.is_full() {
                block.finish(output)?;
            }
        }
    }
    if block.items > 0 {
        block.finish(output)?;
    }
    // Um bloco vazio marca o fim. Sem ele, o arquivo foi cortado.
    output.write_all(&[0; 12])
}

fn header(tree: &Tree, details: Details) -> Vec<u8> {
    let info = Info::of(tree, details);
    let mut header = Vec::new();
    put(&mut header, info.root.len() as u64);
    header.extend_from_slice(&info.root);
    put(&mut header, details.taken.unix() as u64);
    for total in [info.disk.bytes(), info.logical.bytes()] {
        put(&mut header, total);
    }
    for count in [info.files, info.dirs] {
        put(&mut header, count.into());
    }
    let VolumeInfo { id, space } = details.volume;
    put(&mut header, id.is_some().into());
    put(&mut header, id.unwrap_or(0));
    put(&mut header, space.is_some().into());
    let (total, free) = space.unwrap_or_default();
    put(&mut header, total.bytes());
    put(&mut header, free.bytes());
    let root = tree.root();
    header.push(folder_marks(&root));
    put(&mut header, tree.children(root.id()).count() as u64);
    header
}

/// Um número por arquivo com vários nomes, a partir de zero. A identidade do
/// sistema não vai para o arquivo.
fn links(tree: &Tree) -> HashMap<NodeId, u32> {
    let (mut last, mut group) = (None, 0);
    tree.linked_files()
        .map(|(key, id)| {
            if last.is_some_and(|last| last != key) {
                group += 1;
            }
            last = Some(key);
            (id, group)
        })
        .collect()
}

fn folder_marks(folder: &Entry<'_>) -> u8 {
    let mut marks = kind_code(EntryKind::Dir);
    if folder.completeness() == Completeness::Partial {
        marks |= mark::PARTIAL;
    }
    if folder.is_ignored() {
        marks |= mark::IGNORED;
    }
    marks
}

/// Itens à espera de serem gravados, com um vetor por coluna. Valores do mesmo
/// tipo, juntos, ficam bem menores depois de compactados.
#[derive(Default)]
struct Block {
    items: usize,
    bytes: usize,
    columns: [Vec<u8>; COLUMNS],
    /// Data do item anterior da mesma pasta.
    last_date: u64,
}

impl Block {
    fn push(&mut self, tree: &Tree, entry: &Entry<'_>, link: Option<u32>) {
        let name = entry.name();
        self.items += 1;
        // O maior item tem menos de 64 bytes além do nome.
        self.bytes += name.len() + 64;
        self.column(Column::NameLengths, name.len() as u64);
        self.columns[Column::Names as usize].extend_from_slice(name);
        if entry.kind() == EntryKind::Dir {
            self.columns[Column::Marks as usize].push(folder_marks(entry));
            self.column(Column::Folders, tree.children(entry.id()).count() as u64);
            return;
        }
        let attributes = entry.attributes();
        let mut marks = kind_code(entry.kind());
        for (is_on, mark) in [
            (attributes.compressed, mark::COMPRESSED),
            (attributes.online_only, mark::ONLINE_ONLY),
            (link.is_some(), mark::LINKED),
        ] {
            if is_on {
                marks |= mark;
            }
        }
        self.columns[Column::Marks as usize].push(marks);
        if let Some(link) = link {
            self.column(Column::Links, link.into());
        }
        let (logical, disk) = (entry.logical().bytes(), entry.disk().bytes());
        self.column(Column::Logical, logical);
        self.column(Column::Disk, difference(disk, usual_disk(logical)));
        let date = entry.modified().map_or(0, Timestamp::unix) as u64;
        self.column(Column::Dates, difference(date, self.last_date));
        self.last_date = date;
    }

    fn column(&mut self, column: Column, value: u64) {
        put(&mut self.columns[column as usize], value);
    }

    const fn is_full(&self) -> bool {
        self.items >= BLOCK_ITEMS || self.bytes >= BLOCK_BYTES
    }

    /// Grava os itens e começa outro bloco.
    fn finish(&mut self, output: &mut impl Write) -> io::Result<()> {
        let mut raw = Vec::with_capacity(self.bytes);
        put(&mut raw, self.items as u64);
        for column in &self.columns {
            put(&mut raw, column.len() as u64);
        }
        for column in &mut self.columns {
            raw.extend_from_slice(column);
            column.clear();
        }
        (self.items, self.bytes) = (0, 0);
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&raw)?;
        let packed = encoder.finish()?;
        // Os dois tamanhos iguais dizem que o bloco não foi compactado.
        let packed = if packed.len() < raw.len() && raw.len() <= packed.len() * MAX_RATIO {
            &packed
        } else {
            &raw
        };
        // Cabem em 32 bits: um bloco tem no máximo alguns megabytes.
        output.write_all(&(raw.len() as u32).to_le_bytes())?;
        output.write_all(&(packed.len() as u32).to_le_bytes())?;
        output.write_all(&crc32fast::hash(packed).to_le_bytes())?;
        output.write_all(packed)
    }
}
