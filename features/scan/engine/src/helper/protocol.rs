//! Mensagens entre o Hectare e o auxiliar.
//!
//! Cada uma tem o tamanho, o tipo e o conteúdo. Os números vão com o byte menos
//! significativo na frente. Nenhum lado confia no outro: tudo que chega é
//! conferido.

use crate::{
    FallbackReason,
    mft::{Leaf, Marks, MftError, Sink},
};
use hectare_core::Timestamp;
use std::io::{self, Read, Write};

/// Muda quando qualquer mensagem muda.
const VERSION: u32 = 1;
/// Maior conteúdo de uma mensagem. Foi o tamanho mais rápido na medição.
const MAX: usize = 256 << 10;
/// Tamanho do conteúdo e tipo.
const HEADER: usize = 5;

/// Quantos registros estragados o motor aceita, no máximo.
const MAX_DAMAGED: u64 = 100 + u32::MAX as u64 / 100;

// Do auxiliar para o Hectare.
const HELLO: u8 = 1;
const PROGRESS: u8 = 2;
const ITEMS: u8 = 3;
const DONE: u8 = 4;
const FAILED: u8 = 5;
// Do Hectare para o auxiliar.
const JOB: u8 = 16;
const CANCEL: u8 = 17;

// Dentro de `ITEMS`. Qualquer outro valor são as marcas de um item.
const OPEN: u8 = 0x80;
const OPEN_INCOMPLETE: u8 = 0x81;
const RESTART: u8 = 0x82;

/// O único pedido que o auxiliar aceita: ler a MFT de um volume.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Job {
    /// Letra do volume.
    pub(crate) drive: char,
    /// Registro da pasta por onde começar.
    pub(crate) dir: u64,
    pub(crate) threads: u8,
}

/// O que o auxiliar diz.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Reply<'a> {
    /// A primeira mensagem, com a mesma versão.
    Hello,
    Progress {
        items: u64,
        disk: u64,
    },
    /// Itens, para [`deliver`].
    Items(&'a [u8]),
    Done {
        damaged: u64,
    },
    Failed(FallbackReason),
}

/// O que o Hectare diz.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Order {
    Job(Job),
    Cancel,
}

/// Separa as mensagens que chegam.
#[derive(Debug)]
pub(crate) struct Incoming<R> {
    input: R,
    buffer: Vec<u8>,
}

impl<R: Read> Incoming<R> {
    pub(crate) const fn new(input: R) -> Self {
        Self {
            input,
            buffer: Vec::new(),
        }
    }

    /// Espera a próxima mensagem do auxiliar.
    pub(crate) fn reply(&mut self) -> io::Result<Reply<'_>> {
        let (kind, body) = self.next()?;
        let mut body = Fields(body);
        let reply = match kind {
            HELLO if body.u32()? == VERSION => Reply::Hello,
            PROGRESS => Reply::Progress {
                items: body.u64()?,
                disk: body.u64()?,
            },
            ITEMS => Reply::Items(std::mem::take(&mut body.0)),
            DONE => match body.u64()? {
                damaged @ ..=MAX_DAMAGED => Reply::Done { damaged },
                _ => return Err(invalid()),
            },
            FAILED => Reply::Failed(read_reason(&mut body)?),
            _ => return Err(invalid()),
        };
        body.end()?;
        Ok(reply)
    }

    /// Espera a próxima mensagem do Hectare.
    pub(crate) fn order(&mut self) -> io::Result<Order> {
        let (kind, body) = self.next()?;
        let mut body = Fields(body);
        let order = match kind {
            JOB if body.u32()? == VERSION => {
                let [drive, threads] = body.take()?;
                if !drive.is_ascii_uppercase() || threads == 0 {
                    return Err(invalid());
                }
                Order::Job(Job {
                    drive: drive.into(),
                    dir: body.u64()?,
                    threads,
                })
            }
            CANCEL => Order::Cancel,
            _ => return Err(invalid()),
        };
        body.end()?;
        Ok(order)
    }

    fn next(&mut self) -> io::Result<(u8, &[u8])> {
        let mut header = [0; HEADER];
        self.input.read_exact(&mut header)?;
        let [len @ .., kind] = header;
        let len = u32::from_le_bytes(len) as usize;
        if len > MAX {
            return Err(invalid());
        }
        self.buffer.resize(len, 0);
        self.input.read_exact(&mut self.buffer)?;
        Ok((kind, &self.buffer))
    }
}

pub(crate) fn send_hello(output: &mut impl Write) -> io::Result<()> {
    send(output, HELLO, &VERSION.to_le_bytes())
}

pub(crate) fn send_job(output: &mut impl Write, job: &Job) -> io::Result<()> {
    let mut body = VERSION.to_le_bytes().to_vec();
    body.extend([job.drive as u8, job.threads]);
    body.extend(job.dir.to_le_bytes());
    send(output, JOB, &body)
}

pub(crate) fn send_cancel(output: &mut impl Write) -> io::Result<()> {
    send(output, CANCEL, &[])
}

pub(crate) fn send_progress(output: &mut impl Write, items: u64, disk: u64) -> io::Result<()> {
    let body = [items.to_le_bytes(), disk.to_le_bytes()];
    send(output, PROGRESS, body.as_flattened())
}

pub(crate) fn send_done(output: &mut impl Write, damaged: u64) -> io::Result<()> {
    send(output, DONE, &damaged.to_le_bytes())
}

pub(crate) fn send_failed(output: &mut impl Write, reason: FallbackReason) -> io::Result<()> {
    let (kind, code) = match reason {
        FallbackReason::NotNtfs => (1, 0),
        FallbackReason::Denied => (2, 0),
        FallbackReason::Read(code) => (3, code.unwrap_or(0)),
        // O auxiliar não chega a ter os outros motivos.
        _ => (4, 0),
    };
    let mut body = vec![kind];
    body.extend(code.to_le_bytes());
    send(output, FAILED, &body)
}

fn read_reason(body: &mut Fields<'_>) -> io::Result<FallbackReason> {
    let [kind] = body.take()?;
    let code = i32::from_le_bytes(body.take()?);
    match kind {
        1 => Ok(FallbackReason::NotNtfs),
        2 => Ok(FallbackReason::Denied),
        3 => Ok(FallbackReason::Read((code != 0).then_some(code))),
        4 => Ok(FallbackReason::Inconsistent),
        _ => Err(invalid()),
    }
}

fn send(output: &mut impl Write, kind: u8, body: &[u8]) -> io::Result<()> {
    let mut message = vec![0; HEADER];
    message.extend(body);
    seal(&mut message, kind);
    output.write_all(&message)
}

/// Preenche o cabeçalho, que já tem o lugar reservado.
fn seal(message: &mut [u8], kind: u8) {
    // Cabe: quem monta a mensagem respeita `MAX`.
    let len = (message.len() - HEADER) as u32;
    message[..4].copy_from_slice(&len.to_le_bytes());
    message[4] = kind;
}

/// Envia os itens, muitos em cada mensagem.
#[derive(Debug)]
pub(crate) struct Outgoing<W> {
    output: W,
    message: Vec<u8>,
    dirs: u32,
}

impl<W: Write> Outgoing<W> {
    pub(crate) fn new(output: W) -> Self {
        let mut message = Vec::with_capacity(HEADER + MAX);
        message.resize(HEADER, 0);
        Self {
            output,
            message,
            dirs: 1,
        }
    }

    /// Envia o que falta.
    pub(crate) fn flush(&mut self) -> Result<(), MftError> {
        if self.message.len() > HEADER {
            seal(&mut self.message, ITEMS);
            let sent = self.output.write_all(&self.message);
            self.message.truncate(HEADER);
            sent.map_err(MftError::Sink)?;
        }
        Ok(())
    }

    /// Reserva espaço, porque nada fica dividido entre duas mensagens.
    fn room(&mut self, len: usize) -> Result<(), MftError> {
        if self.message.len() + len > HEADER + MAX {
            self.flush()?;
        }
        Ok(())
    }

    fn item(&mut self, marks: u8, name: &[u8]) -> Result<(), MftError> {
        // Um nome do NTFS tem até 255 unidades, ou 765 bytes.
        let len = u16::try_from(name.len()).map_err(|_| MftError::Inconsistent)?;
        self.room(name.len() + LARGEST_ITEM)?;
        self.message.push(marks);
        self.message.extend(len.to_le_bytes());
        self.message.extend(name);
        Ok(())
    }
}

/// Um item, sem o nome.
const LARGEST_ITEM: usize = 27;

impl<W: Write> Sink for Outgoing<W> {
    fn open(&mut self, dir: u32, incomplete: bool) -> Result<(), MftError> {
        self.room(5)?;
        self.message
            .push(if incomplete { OPEN_INCOMPLETE } else { OPEN });
        self.message.extend(dir.to_le_bytes());
        Ok(())
    }

    fn dir(&mut self, name: &[u8]) -> Result<u32, MftError> {
        self.item(Marks::DIR, name)?;
        let number = self.dirs;
        self.dirs = number.checked_add(1).ok_or(MftError::Inconsistent)?;
        Ok(number)
    }

    fn leaf(&mut self, name: &[u8], leaf: &Leaf) -> Result<(), MftError> {
        self.item(leaf.marks.bits(), name)?;
        self.message.extend(leaf.disk.to_le_bytes());
        self.message.extend(leaf.logical.to_le_bytes());
        // Cabe: a data tem 32 bits, e zero quer dizer que não há.
        let modified = leaf.modified.map_or(0, |time| time.unix() as u32);
        self.message.extend(modified.to_le_bytes());
        if leaf.marks.has(Marks::SHARED) {
            self.message.extend(leaf.record.to_le_bytes());
        }
        Ok(())
    }

    fn restart(&mut self) -> Result<(), MftError> {
        self.room(1)?;
        self.message.push(RESTART);
        self.dirs = 1;
        Ok(())
    }
}

/// Entrega a `sink` os itens de uma mensagem.
pub(crate) fn deliver(items: &[u8], sink: &mut impl Sink) -> Result<(), MftError> {
    let mut items = Fields(items);
    while !items.0.is_empty() {
        let [kind] = items.take().map_err(|_| MftError::Inconsistent)?;
        read_item(kind, &mut items, sink)?;
    }
    Ok(())
}

fn read_item(kind: u8, items: &mut Fields<'_>, sink: &mut impl Sink) -> Result<(), MftError> {
    let bad = |_| MftError::Inconsistent;
    match kind {
        OPEN | OPEN_INCOMPLETE => {
            let dir = items.u32().map_err(bad)?;
            return sink.open(dir, kind == OPEN_INCOMPLETE);
        }
        RESTART => return sink.restart(),
        _ => {}
    }
    let marks = Marks::from_bits(kind).ok_or(MftError::Inconsistent)?;
    let len = u16::from_le_bytes(items.take().map_err(bad)?);
    let name = items.bytes(len.into()).map_err(bad)?;
    if kind == Marks::DIR {
        return sink.dir(name).map(drop);
    }
    if marks.has(Marks::DIR) {
        return Err(MftError::Inconsistent);
    }
    let leaf = Leaf {
        marks,
        disk: items.u64().map_err(bad)?,
        logical: items.u64().map_err(bad)?,
        modified: Timestamp::from_unix(items.u32().map_err(bad)?.into()),
        record: if marks.has(Marks::SHARED) {
            items.u32().map_err(bad)?
        } else {
            0
        },
    };
    sink.leaf(name, &leaf)
}

/// Lê os campos de uma mensagem, sem passar do fim.
struct Fields<'a>(&'a [u8]);

impl<'a> Fields<'a> {
    fn bytes(&mut self, len: usize) -> io::Result<&'a [u8]> {
        let (field, rest) = self.0.split_at_checked(len).ok_or_else(invalid)?;
        self.0 = rest;
        Ok(field)
    }

    fn take<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let (field, rest) = self.0.split_first_chunk().ok_or_else(invalid)?;
        self.0 = rest;
        Ok(*field)
    }

    fn u32(&mut self) -> io::Result<u32> {
        self.take().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> io::Result<u64> {
        self.take().map(u64::from_le_bytes)
    }

    fn end(&self) -> io::Result<()> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(invalid())
        }
    }
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}
