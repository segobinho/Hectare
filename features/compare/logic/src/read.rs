//! Abre uma leitura salva.
//!
//! O arquivo pode ter sido cortado, alterado ou feito de propósito para
//! atrapalhar. Nenhum número dele é usado antes de ser conferido, e a memória
//! só cresce junto com o que já foi lido.

use crate::format::{
    COLUMNS, Column, Details, Info, MAGIC, MAX_BLOCK, MAX_DEPTH, MAX_HEADER, MAX_RATIO, VERSION,
    VolumeInfo, mark, restore, take, usual_disk,
};
use flate2::read::DeflateDecoder;
use hectare_core::{
    Attributes, Batch, ByteSize, DirId, FileKey, Item, Timestamp, Tree, TreeBuilder, TreeError,
};
use std::{
    collections::VecDeque,
    io::{self, Read},
    sync::atomic::{AtomicBool, Ordering},
};
use thiserror::Error;

/// Quanto um lote cresce antes de ir para a árvore.
const BATCH_BYTES: usize = 1 << 20;

/// Motivo pelo qual uma leitura salva não abriu.
#[derive(Debug, Error)]
pub enum ReadError {
    /// O arquivo não é uma leitura salva.
    #[error("este arquivo não é uma leitura do Hectare")]
    NotASnapshot,
    /// O arquivo é de uma versão mais nova do Hectare.
    #[error("este arquivo foi salvo por uma versão mais nova do Hectare")]
    Newer,
    /// O arquivo foi cortado ou alterado.
    #[error("o arquivo está danificado")]
    Damaged,
    /// Alguém desistiu.
    #[error("a abertura foi cancelada")]
    Cancelled,
    /// O sistema não deixou ler.
    #[error("não foi possível ler o arquivo")]
    Io(#[source] io::Error),
}

impl From<io::Error> for ReadError {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::UnexpectedEof => Self::Damaged,
            _ => Self::Io(error),
        }
    }
}

/// Um arquivo nosso nunca passa dos limites da árvore.
impl From<TreeError> for ReadError {
    fn from(_: TreeError) -> Self {
        Self::Damaged
    }
}

/// Lê só o resumo, que fica no começo do arquivo.
///
/// # Errors
///
/// Os de [`ReadError`], menos o cancelamento.
pub fn read_info(input: &mut impl Read) -> Result<Info, ReadError> {
    Ok(read_header(input)?.0)
}

/// Lê a árvore inteira. `cancel` interrompe a leitura quando passa a valer.
///
/// # Errors
///
/// Os de [`ReadError`]. Um arquivo com qualquer parte errada é recusado
/// inteiro.
pub fn read(input: &mut impl Read, cancel: &AtomicBool) -> Result<(Info, Tree), ReadError> {
    let (info, root) = read_header(input)?;
    let mut target = Target::new(&info.root, root)?;
    let mut raw = Vec::new();
    while read_block(input, &mut raw)? {
        if cancel.load(Ordering::Relaxed) {
            return Err(ReadError::Cancelled);
        }
        target.add_block(&raw)?;
    }
    if input.read(&mut [0])? != 0 {
        return Err(ReadError::Damaged);
    }
    let tree = target.finish()?;
    if Info::of(&tree, info.details) != info {
        return Err(ReadError::Damaged);
    }
    Ok((info, tree))
}

/// Uma pasta que já apareceu e ainda não recebeu o conteúdo.
#[derive(Clone, Copy)]
struct Folder {
    items: u32,
    is_partial: bool,
}

fn read_header(input: &mut impl Read) -> Result<(Info, Folder), ReadError> {
    let mut start = [0; MAGIC.len() + 2];
    let read = read_up_to(input, &mut start)?;
    if read < MAGIC.len() || start[..MAGIC.len()] != MAGIC {
        return Err(ReadError::NotASnapshot);
    }
    if read < start.len() {
        return Err(ReadError::Damaged);
    }
    if u16::from_le_bytes([start[8], start[9]]) > VERSION {
        return Err(ReadError::Newer);
    }
    let [size, check] = numbers(input)?;
    if size as usize > MAX_HEADER {
        return Err(ReadError::Damaged);
    }
    let mut header = vec![0; size as usize];
    input.read_exact(&mut header)?;
    if !is_intact(&header, check) {
        return Err(ReadError::Damaged);
    }
    parse_header(&header).ok_or(ReadError::Damaged)
}

fn parse_header(mut header: &[u8]) -> Option<(Info, Folder)> {
    let input = &mut header;
    let length = usize::try_from(take(input)?).ok()?;
    let (root, rest) = input.split_at_checked(length)?;
    *input = rest;
    let taken = Timestamp::from_unix(i64::try_from(take(input)?).ok()?)?;
    let (disk, logical) = (ByteSize::new(take(input)?), ByteSize::new(take(input)?));
    let files = u32::try_from(take(input)?).ok()?;
    let dirs = u32::try_from(take(input)?).ok()?;
    let (has_id, id) = (take(input)? != 0, take(input)?);
    let has_space = take(input)? != 0;
    let space = (ByteSize::new(take(input)?), ByteSize::new(take(input)?));
    let (&marks, rest) = input.split_first()?;
    *input = rest;
    let folder = folder(marks, take(input)?)?;
    let volume = VolumeInfo {
        id: has_id.then_some(id),
        space: has_space.then_some(space),
    };
    let info = Info {
        root: root.to_vec(),
        details: Details { taken, volume },
        disk,
        logical,
        files,
        dirs,
    };
    // A raiz nunca fica de fora da leitura.
    (input.is_empty() && marks & mark::IGNORED == 0).then_some((info, folder))
}

fn folder(marks: u8, items: u64) -> Option<Folder> {
    let is_folder = marks & mark::KIND == 1 && marks & !mark::FOLDER == 0;
    is_folder.then_some(Folder {
        items: u32::try_from(items).ok()?,
        is_partial: marks & mark::PARTIAL != 0,
    })
}

/// Põe o próximo bloco em `raw`, já descompactado. Devolve `false` no fim.
fn read_block(input: &mut impl Read, raw: &mut Vec<u8>) -> Result<bool, ReadError> {
    let [size, packed_size, check] = numbers(input)?;
    if (size, packed_size, check) == (0, 0, 0) {
        return Ok(false);
    }
    let (size, packed_size) = (size as usize, packed_size as usize);
    if size > MAX_BLOCK || packed_size > size || size > packed_size.saturating_mul(MAX_RATIO) {
        return Err(ReadError::Damaged);
    }
    let mut packed = vec![0; packed_size];
    input.read_exact(&mut packed)?;
    if !is_intact(&packed, check) {
        return Err(ReadError::Damaged);
    }
    if packed_size == size {
        *raw = packed;
        return Ok(true);
    }
    raw.clear();
    // Um byte a mais mostra que o conteúdo é maior do que o prometido.
    let limit = size as u64 + 1;
    let mut decoder = DeflateDecoder::new(&packed[..]).take(limit);
    let done = decoder.read_to_end(raw);
    let used = decoder.get_ref().total_in();
    if done.is_err() || raw.len() != size || used != packed_size as u64 {
        return Err(ReadError::Damaged);
    }
    Ok(true)
}

/// Confere um trecho. Os testes com dados aleatórios pulam esta parte, porque
/// quase nada passaria dela.
fn is_intact(bytes: &[u8], check: u32) -> bool {
    cfg!(fuzzing) || crc32fast::hash(bytes) == check
}

fn numbers<const N: usize>(input: &mut impl Read) -> Result<[u32; N], ReadError> {
    let mut found = [0; N];
    for number in &mut found {
        let mut bytes = [0; 4];
        input.read_exact(&mut bytes)?;
        *number = u32::from_le_bytes(bytes);
    }
    Ok(found)
}

/// Lê até encher `buffer` ou até o fim do arquivo.
fn read_up_to(input: &mut impl Read, buffer: &mut [u8]) -> io::Result<usize> {
    let mut read = 0;
    while read < buffer.len() {
        match input.read(&mut buffer[read..]) {
            Ok(0) => break,
            Ok(count) => read += count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(read)
}

/// A árvore que está sendo refeita.
struct Target {
    builder: TreeBuilder,
    /// Pastas que esperam o conteúdo, na ordem em que ele vem.
    waiting: VecDeque<Waiting>,
    /// Pasta que está recebendo itens.
    open: Option<Open>,
}

#[derive(Clone, Copy)]
struct Waiting {
    dir: DirId,
    folder: Folder,
    /// Quantas pastas há acima desta.
    depth: u32,
}

struct Open {
    folder: Folder,
    batch: Batch,
    dir: DirId,
    depth: u32,
    last_date: u64,
}

impl Target {
    fn new(root_path: &[u8], root: Folder) -> Result<Self, ReadError> {
        let builder = TreeBuilder::new(root_path)?;
        let waiting = VecDeque::from([Waiting {
            dir: builder.root_dir(),
            folder: root,
            depth: 0,
        }]);
        Ok(Self {
            builder,
            waiting,
            open: None,
        })
    }

    fn add_block(&mut self, raw: &[u8]) -> Result<(), ReadError> {
        let (items, mut columns) = split(raw).ok_or(ReadError::Damaged)?;
        for _ in 0..items {
            self.open_next()?;
            let Some(open) = &mut self.open else {
                return Err(ReadError::Damaged);
            };
            let next = columns.next(open.last_date).ok_or(ReadError::Damaged)?;
            let item = match next.content {
                Content::Leaf { item, date } => {
                    open.last_date = date;
                    item
                }
                Content::Folder(folder) => {
                    let id = self.builder.dir_ids().next()?;
                    if open.depth >= MAX_DEPTH {
                        return Err(ReadError::Damaged);
                    }
                    self.waiting.push_back(Waiting {
                        dir: id,
                        folder,
                        depth: open.depth + 1,
                    });
                    Item::dir(id)
                }
                Content::Ignored => Item::ignored_dir(self.builder.dir_ids().next()?),
            };
            open.batch.push(next.name, item)?;
            open.folder.items -= 1;
            if open.folder.items > 0 && open.batch.bytes() >= BATCH_BYTES {
                let mut full = std::mem::replace(&mut open.batch, Batch::new(open.dir));
                full.mark_continues();
                self.builder.add(&full)?;
            }
        }
        columns.is_empty().then_some(()).ok_or(ReadError::Damaged)
    }

    /// Fecha as pastas que já têm tudo e abre a próxima que espera itens.
    fn open_next(&mut self) -> Result<(), ReadError> {
        while self.open.as_ref().is_none_or(|open| open.folder.items == 0) {
            self.close()?;
            let Some(Waiting { dir, folder, depth }) = self.waiting.pop_front() else {
                break;
            };
            self.open = Some(Open {
                folder,
                batch: Batch::new(dir),
                dir,
                depth,
                last_date: 0,
            });
        }
        Ok(())
    }

    fn close(&mut self) -> Result<(), ReadError> {
        if let Some(mut open) = self.open.take() {
            if open.folder.is_partial {
                open.batch.mark_incomplete();
            }
            self.builder.add(&open.batch)?;
        }
        Ok(())
    }

    fn finish(mut self) -> Result<Tree, ReadError> {
        self.open_next()?;
        // Uma pasta que ainda espera itens quer dizer que faltou um pedaço.
        if self.open.is_some() {
            return Err(ReadError::Damaged);
        }
        Ok(self.builder.finish()?)
    }
}

/// O que ainda falta ler de cada coluna de um bloco.
struct Columns<'a>([&'a [u8]; COLUMNS]);

struct Next<'a> {
    name: &'a [u8],
    content: Content,
}

enum Content {
    Leaf { item: Item, date: u64 },
    Folder(Folder),
    Ignored,
}

fn split(raw: &[u8]) -> Option<(u64, Columns<'_>)> {
    let mut rest = raw;
    let items = take(&mut rest)?;
    let mut sizes = [0; COLUMNS];
    for size in &mut sizes {
        *size = usize::try_from(take(&mut rest)?).ok()?;
    }
    let mut columns = [&[][..]; COLUMNS];
    for (column, size) in columns.iter_mut().zip(sizes) {
        (*column, rest) = rest.split_at_checked(size)?;
    }
    // Cada item tem uma marca. Um bloco vazio só existe no fim do arquivo.
    let is_whole = rest.is_empty() && items > 0;
    let has_marks = columns[Column::Marks as usize].len() as u64 == items;
    (is_whole && has_marks).then_some((items, Columns(columns)))
}

impl<'a> Columns<'a> {
    fn next(&mut self, last_date: u64) -> Option<Next<'a>> {
        let length = usize::try_from(self.number(Column::NameLengths)?).ok()?;
        let name = self.bytes(Column::Names, length)?;
        let marks = self.bytes(Column::Marks, 1)?[0];
        if marks & mark::KIND == 1 {
            let folder = folder(marks, self.number(Column::Folders)?)?;
            let content = if marks & mark::IGNORED == 0 {
                Content::Folder(folder)
            } else if folder.items == 0 && !folder.is_partial {
                Content::Ignored
            } else {
                return None;
            };
            return Some(Next { name, content });
        }
        if marks & !mark::LEAF != 0 {
            return None;
        }
        let logical = self.number(Column::Logical)?;
        let disk = restore(self.number(Column::Disk)?, usual_disk(logical));
        let sizes = (ByteSize::new(disk), ByteSize::new(logical));
        let item = match marks & mark::KIND {
            0 => Item::file(sizes.0, sizes.1),
            2 => Item::link(sizes.0, sizes.1),
            _ if sizes == (ByteSize::ZERO, ByteSize::ZERO) => Item::other(),
            _ => return None,
        };
        let date = restore(self.number(Column::Dates)?, last_date);
        let modified = match date {
            0 => None,
            date => Some(Timestamp::from_unix(i64::try_from(date).ok()?)?),
        };
        let mut item = item.with_modified(modified).with_attributes(Attributes {
            online_only: marks & mark::ONLINE_ONLY != 0,
            compressed: marks & mark::COMPRESSED != 0,
        });
        if marks & mark::LINKED != 0 {
            item = item.with_key(FileKey(self.number(Column::Links)?.into()));
        }
        let content = Content::Leaf { item, date };
        Some(Next { name, content })
    }

    fn number(&mut self, column: Column) -> Option<u64> {
        take(&mut self.0[column as usize])
    }

    fn bytes(&mut self, column: Column, count: usize) -> Option<&'a [u8]> {
        let (bytes, rest) = self.0[column as usize].split_at_checked(count)?;
        self.0[column as usize] = rest;
        Some(bytes)
    }

    fn is_empty(&self) -> bool {
        self.0.iter().all(|column| column.is_empty())
    }
}
