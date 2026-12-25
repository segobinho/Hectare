//! Lê e interpreta a tabela em várias threads.
//!
//! Cada thread pega um bloco, lê e guarda só o que a árvore precisa. A tabela
//! não segue a ordem das pastas, então tudo fica na memória até o fim. Por
//! isso os dados são compactos e crescem em blocos, sem copiar o que já existe.

use super::{
    MftError, Request,
    reader::{ALIGN, Buffer, Source, Table},
};
use crate::{
    Control,
    sys::{attributes, wtf8},
};
use hectare_core::{Timestamp, TreeError};
use hectare_ntfs::{Boot, FileParts, FileRef, Kind, NtfsError, Record};
use std::{
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
    },
    thread,
};

/// Quanto cada thread lê por vez. Em um disco lento, blocos maiores atrasam o
/// cancelamento.
const BLOCK: usize = 1 << 20;
/// Mais threads que isto não aceleram: o limite passa a ser o disco.
const MAX_READERS: usize = 8;
/// Em HD, uma thread lê enquanto a outra interpreta.
const READERS_IN_ORDER: usize = 2;
/// Quantas vezes um registro gravado pela metade é relido.
const RETRIES: usize = 3;

/// Itens em cada bloco de memória.
const ITEMS: usize = 4096;
/// Bytes em cada bloco de nomes.
const NAMES: usize = 128 << 10;
/// Bits da posição de um item que dizem em que thread ele foi lido.
const PART_BITS: u32 = 4;
const _: () = assert!(MAX_READERS < 1 << PART_BITS);

/// Arquivo que o Windows compactou por fora do NTFS.
const WOF: u32 = 0x8000_0017;

/// Antes de cada nome ficam o tamanho dele, a contagem da pasta-mãe e as
/// marcas. Depois do nome de uma pasta fica a contagem dela.
const HEADER: usize = 5;

/// O que um item é.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Marks(u8);

impl Marks {
    pub(crate) const DIR: u8 = 1;
    pub(crate) const LINK: u8 = 2;
    pub(crate) const COMPRESSED: u8 = 4;
    pub(crate) const ONLINE: u8 = 8;
    /// O arquivo tem outros nomes.
    pub(crate) const SHARED: u8 = 16;
    const ALL: u8 = 31;

    /// Devolve `None` se houver uma marca desconhecida.
    pub(crate) fn from_bits(bits: u8) -> Option<Self> {
        (bits & !Self::ALL == 0).then_some(Self(bits))
    }

    pub(crate) const fn bits(self) -> u8 {
        self.0
    }

    pub(crate) const fn has(self, mark: u8) -> bool {
        self.0 & mark != 0
    }
}

/// Um nome de um arquivo ou de uma pasta.
///
/// Os números de 64 bits estão divididos para que nada seja desperdiçado com
/// alinhamento: são 32 bytes.
#[derive(Clone, Copy, Debug)]
struct Entry {
    parent: u32,
    record: u32,
    name: u32,
    modified: u32,
    disk: [u32; 2],
    logical: [u32; 2],
}

/// Um item, já desempacotado.
#[derive(Clone, Copy, Debug)]
pub(super) struct Item<'a> {
    pub(super) record: u32,
    pub(super) parent: u32,
    pub(super) parent_sequence: u16,
    /// Quantas vezes o registro foi reaproveitado. Só em pastas.
    pub(super) sequence: Option<u16>,
    pub(super) marks: Marks,
    pub(super) name: &'a [u8],
    pub(super) modified: Option<Timestamp>,
    pub(super) disk: u64,
    pub(super) logical: u64,
}

/// Lugar de um item: a thread que o leu e a ordem em que apareceu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Place(u32);

/// O que uma thread leu.
#[derive(Debug, Default)]
pub(super) struct Part {
    entries: Vec<Vec<Entry>>,
    names: Vec<Vec<u8>>,
    /// Registros de arquivos que não cabem em um só.
    split: Vec<Piece>,
    damaged: u64,
    encoded: Vec<u8>,
}

/// Parte de um arquivo dividido em vários registros.
#[derive(Debug)]
struct Piece {
    owner: FileRef,
    is_base: bool,
    parts: FileParts,
    names: Vec<(FileRef, Vec<u16>)>,
}

/// Tudo que foi lido.
#[derive(Debug)]
pub(super) struct Read {
    parts: Vec<Part>,
    /// Registros que não puderam ser interpretados.
    pub(super) damaged: u64,
}

/// Lê a tabela inteira, ou até o cancelamento.
pub(super) fn read(
    source: &impl Source,
    table: &Table,
    request: &Request,
    control: &Control,
) -> Result<Read, MftError> {
    // Os números de registro cabem em 32 bits, que é o limite do NTFS.
    if table.records() > u64::from(u32::MAX) {
        return Err(MftError::Inconsistent);
    }
    let mut starts: Vec<u64> = (0..table.len()).step_by(BLOCK).collect();
    if request.in_order {
        starts.sort_unstable_by_key(|&at| table.position(at));
    }
    let shared = Shared {
        source,
        table,
        control,
        starts,
        next: AtomicUsize::new(0),
        turn: request.in_order.then(Mutex::default),
        failed: AtomicBool::new(false),
    };
    let readers = if request.in_order {
        READERS_IN_ORDER
    } else {
        MAX_READERS
    };
    let results = thread::scope(|scope| {
        // Esta thread também trabalha, então a falta das outras só atrasa.
        let extra: Vec<_> = (1..request.threads.min(readers))
            .filter_map(|_| {
                let work = || shared.work();
                thread::Builder::new().spawn_scoped(scope, work).ok()
            })
            .collect();
        let mut results = vec![shared.work()];
        for thread in extra {
            match thread.join() {
                Ok(result) => results.push(result),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        results
    });
    let mut read = Read {
        parts: results.into_iter().collect::<Result<_, _>>()?,
        damaged: 0,
    };
    read.join_split(table.boot(), control.is_cancelled())?;
    read.damaged += read.parts.iter().map(|part| part.damaged).sum::<u64>();
    // Alguns registros estragados são esperados em um disco em uso. Muitos
    // dizem que a tabela não é confiável.
    if read.damaged > 100 + table.records() / 100 {
        return Err(MftError::Inconsistent);
    }
    Ok(read)
}

struct Shared<'a, S> {
    source: &'a S,
    table: &'a Table,
    control: &'a Control,
    /// Onde cada bloco começa, na ordem em que devem ser lidos.
    starts: Vec<u64>,
    next: AtomicUsize,
    /// Em HD, quem lê segura a vez, para a cabeça do disco não ir e voltar.
    turn: Option<Mutex<()>>,
    failed: AtomicBool,
}

impl<S: Source> Shared<'_, S> {
    fn work(&self) -> Result<Part, MftError> {
        let mut part = Part::default();
        let mut buffer = Buffer::new(BLOCK);
        let mut single = Buffer::new(ALIGN);
        while !self.control.is_cancelled() && !self.failed.load(Relaxed) {
            let Some((at, bytes)) = self.next_block(&mut buffer)? else {
                break;
            };
            self.interpret(at, bytes, &mut single, &mut part)
                .inspect_err(|_| self.failed.store(true, Relaxed))?;
        }
        Ok(part)
    }

    /// Escolhe e lê o próximo bloco. Devolve só a parte já gravada da tabela.
    fn next_block<'b>(
        &self,
        buffer: &'b mut Buffer,
    ) -> Result<Option<(u64, &'b mut [u8])>, MftError> {
        let turn = self.turn.as_ref();
        let _turn = turn.map(|turn| turn.lock().unwrap_or_else(PoisonError::into_inner));
        // Pode ter mudado enquanto esta thread esperava a vez.
        if self.control.is_cancelled() {
            return Ok(None);
        }
        let Some(&at) = self.starts.get(self.next.fetch_add(1, Relaxed)) else {
            return Ok(None);
        };
        let written = usize::try_from(self.table.len() - at).unwrap_or(BLOCK);
        let wanted = written.min(BLOCK);
        let len = self.table.read_len(at, wanted.next_multiple_of(ALIGN));
        self.table
            .read(self.source, at, buffer.slice(len))
            .inspect_err(|_| self.failed.store(true, Relaxed))?;
        Ok(Some((at, buffer.slice(wanted))))
    }

    fn interpret(
        &self,
        at: u64,
        bytes: &mut [u8],
        single: &mut Buffer,
        part: &mut Part,
    ) -> Result<(), MftError> {
        let boot = self.table.boot();
        let size = boot.record_size as usize;
        let first = at / size as u64;
        let (mut items, mut disk) = (0, 0);
        for (index, record) in (first..).zip(bytes.chunks_exact_mut(size)) {
            // Um registro em branco nunca foi usado.
            if record.starts_with(&[0; 4]) && record.iter().all(|&byte| byte == 0) {
                continue;
            }
            let mut result = part.add(index, record, boot);
            for _ in 0..RETRIES {
                if !matches!(result, Err(MftError::Ntfs(_))) {
                    break;
                }
                // O Windows pode estar gravando este registro agora.
                let record = self.table.read_record(self.source, index, single)?;
                result = part.add(index, record, boot);
            }
            match result {
                Ok(added) => {
                    items += added.0;
                    disk += added.1;
                }
                Err(MftError::Ntfs(_)) => part.damaged += 1,
                Err(error) => return Err(error),
            }
        }
        self.control.add_items(items, disk);
        Ok(())
    }
}

impl Part {
    /// Interpreta um registro e guarda os nomes dele. Se falhar, não guarda
    /// nada. Devolve quantos nomes foram e o espaço deles.
    fn add(&mut self, index: u64, bytes: &mut [u8], boot: &Boot) -> Result<(u64, u64), MftError> {
        let record = Record::parse(bytes)?;
        if !record.in_use() {
            return Ok((0, 0));
        }
        let parts = FileParts::read(&record)?;
        let is_split = record.base().is_some()
            || record.attributes().any(|attribute| {
                attribute.is_ok_and(|attribute| attribute.kind == Kind::ATTRIBUTE_LIST)
            });
        if is_split {
            let own = FileRef::from_raw(index | u64::from(record.sequence()) << 48);
            let names: Result<_, NtfsError> = record
                .names()
                .map(|name| name.map(|name| (name.parent, name.units().collect())))
                .collect();
            self.split.push(Piece {
                owner: record.base().unwrap_or(own),
                is_base: record.base().is_none(),
                parts,
                names: names?,
            });
            return Ok((0, 0));
        }
        // `FileParts::read` já conferiu todos os nomes.
        let names = || record.names().filter_map(Result::ok);
        let count = names().count();
        let file = File::new(index, record.sequence(), &parts, count, boot);
        for name in names() {
            self.push(&file, name.parent, name.units())?;
        }
        Ok((count as u64, file.disk))
    }

    /// Guarda um nome de um arquivo.
    fn push(
        &mut self,
        file: &File,
        parent: FileRef,
        name: impl Iterator<Item = u16>,
    ) -> Result<(), MftError> {
        wtf8::encode(name, &mut self.encoded);
        let needed = HEADER + self.encoded.len() + size_of::<u16>();
        if self
            .names
            .last()
            .is_none_or(|page| page.len() + needed > NAMES)
        {
            self.names.push(Vec::with_capacity(NAMES));
        }
        if self.entries.last().is_none_or(|page| page.len() == ITEMS) {
            self.entries.push(Vec::with_capacity(ITEMS));
        }
        let page = self.names.len() - 1;
        let items = (self.entries.len() - 1) * ITEMS;
        let (Some(names), Some(entries)) = (self.names.last_mut(), self.entries.last_mut()) else {
            return Ok(());
        };
        let position = u32::try_from(page * NAMES + names.len());
        if items + entries.len() >= 1 << (u32::BITS - PART_BITS) {
            return Err(TreeError::TooManyItems.into());
        }
        entries.push(Entry {
            // Um número que não cabe não é de nenhum registro.
            parent: u32::try_from(parent.index()).unwrap_or(u32::MAX),
            record: file.record,
            name: position.map_err(|_| TreeError::TooManyItems)?,
            modified: file.modified,
            disk: split(file.disk),
            logical: split(file.logical),
        });
        // Um nome tem até 255 unidades, de até 3 bytes cada uma.
        names.extend((self.encoded.len() as u16).to_le_bytes());
        names.extend(parent.sequence().to_le_bytes());
        names.push(file.marks.0);
        names.extend_from_slice(&self.encoded);
        if file.marks.has(Marks::DIR) {
            names.extend(file.sequence.to_le_bytes());
        }
        Ok(())
    }

    fn len(&self) -> usize {
        let last = self.entries.last().map_or(0, Vec::len);
        self.entries.len().saturating_sub(1) * ITEMS + last
    }

    fn item(&self, index: usize) -> Item<'_> {
        let entry = &self.entries[index / ITEMS][index % ITEMS];
        let position = entry.name as usize;
        let bytes = &self.names[position / NAMES][position % NAMES..];
        let number = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        let marks = Marks(bytes[4]);
        let (name, rest) = bytes[HEADER..].split_at(number(0).into());
        let sequence = marks.has(Marks::DIR).then(|| [rest[0], rest[1]]);
        Item {
            record: entry.record,
            parent: entry.parent,
            parent_sequence: number(2),
            sequence: sequence.map(u16::from_le_bytes),
            marks,
            name,
            modified: Timestamp::from_unix(entry.modified.into()),
            disk: join(entry.disk),
            logical: join(entry.logical),
        }
    }
}

const fn split(value: u64) -> [u32; 2] {
    [(value >> 32) as u32, value as u32]
}

fn join([high, low]: [u32; 2]) -> u64 {
    u64::from(high) << 32 | u64::from(low)
}

/// O que é igual em todos os nomes de um arquivo.
#[derive(Debug)]
struct File {
    record: u32,
    sequence: u16,
    marks: Marks,
    modified: u32,
    disk: u64,
    logical: u64,
}

impl File {
    fn new(index: u64, sequence: u16, parts: &FileParts, names: usize, boot: &Boot) -> Self {
        let facts = parts.facts();
        let has = |flags: u32| facts.attributes & flags != 0;
        let tag = facts.reparse_tag.unwrap_or(0);
        let is_link = attributes::is_link(facts.attributes, tag);
        let packed = facts.reparse_tag == Some(WOF) && facts.disk > 0;
        let mut marks = 0;
        for (mark, on) in [
            (Marks::DIR, has(attributes::DIRECTORY) && !is_link),
            (Marks::LINK, is_link),
            (Marks::COMPRESSED, has(attributes::COMPRESSED) || packed),
            (Marks::ONLINE, has(attributes::ONLINE)),
            (Marks::SHARED, names > 1),
        ] {
            if on {
                marks |= mark;
            }
        }
        // Quando o conteúdo compactado é tão pequeno que fica no próprio
        // registro, o Windows informa um cluster inteiro.
        let unit = if packed { boot.cluster_size } else { 1 };
        let modified = attributes::timestamp(facts.modified);
        Self {
            // `read` já conferiu que os números cabem.
            record: index as u32,
            sequence,
            marks: Marks(marks),
            modified: modified.map_or(0, |time| time.unix() as u32),
            disk: facts.disk.next_multiple_of(unit.into()),
            logical: facts.logical,
        }
    }
}

impl Read {
    /// Junta os arquivos que ocupam mais de um registro.
    fn join_split(&mut self, boot: &Boot, cancelled: bool) -> Result<(), MftError> {
        let mut pieces = Vec::new();
        for part in &mut self.parts {
            pieces.append(&mut part.split);
        }
        pieces.sort_unstable_by_key(|piece| piece.owner);
        let mut joined = Part::default();
        for pieces in pieces.chunk_by(|a, b| a.owner == b.owner) {
            // Sem o registro principal, não dá para confiar no resto. Em uma
            // leitura cancelada, ele só não foi lido ainda.
            if !pieces.iter().any(|piece| piece.is_base) {
                self.damaged += u64::from(!cancelled);
                continue;
            }
            let mut parts = FileParts::default();
            pieces.iter().for_each(|piece| parts.join(&piece.parts));
            let names = || pieces.iter().flat_map(|piece| &piece.names);
            let owner = pieces[0].owner;
            let count = names().count();
            let file = File::new(owner.index(), owner.sequence(), &parts, count, boot);
            for (parent, name) in names() {
                joined.push(&file, *parent, name.iter().copied())?;
            }
        }
        self.parts.push(joined);
        Ok(())
    }

    /// Todos os itens, em ordem de leitura.
    pub(super) fn items(&self) -> impl Iterator<Item = (Place, Item<'_>)> {
        (0..).zip(&self.parts).flat_map(|(number, part)| {
            let place = move |index| Place(number << (u32::BITS - PART_BITS) | index as u32);
            (0..part.len()).map(move |index| (place(index), part.item(index)))
        })
    }

    pub(super) fn item(&self, place: Place) -> Item<'_> {
        let bits = u32::BITS - PART_BITS;
        let index = place.0 & ((1 << bits) - 1);
        self.parts[(place.0 >> bits) as usize].item(index as usize)
    }
}
