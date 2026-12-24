//! Acha a MFT no disco e lê partes dela.

use super::MftError;
use hectare_ntfs::{Body, Boot, Kind, Record, runs};
use std::io;

/// Alinhamento das leituras, na memória e no disco. É o maior setor que o NTFS
/// aceita, e a leitura sem cache exige múltiplos do setor.
pub(super) const ALIGN: usize = 4096;

/// De onde os bytes do volume vêm.
pub(crate) trait Source: Sync {
    /// Enche `buffer` com os bytes a partir de `offset`. A posição e o tamanho
    /// são múltiplos do setor.
    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> io::Result<()>;
}

/// Memória que começa em um múltiplo de [`ALIGN`].
#[derive(Debug)]
pub(crate) struct Buffer {
    bytes: Vec<u8>,
    start: usize,
}

impl Buffer {
    pub(crate) fn new(len: usize) -> Self {
        let bytes = vec![0; len + ALIGN];
        let start = bytes.as_ptr().align_offset(ALIGN).min(ALIGN);
        Self { bytes, start }
    }

    /// Os primeiros `len` bytes. `len` não passa do tamanho pedido.
    pub(crate) fn slice(&mut self, len: usize) -> &mut [u8] {
        &mut self.bytes[self.start..][..len]
    }
}

/// Um pedaço da tabela que está inteiro em um lugar do disco.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Piece {
    /// Posição na tabela.
    at: u64,
    /// Posição no volume.
    disk: u64,
    len: u64,
}

/// Onde a tabela está.
#[derive(Debug)]
pub(crate) struct Table {
    boot: Boot,
    /// Na ordem da tabela, sem falhas entre um e outro.
    pieces: Vec<Piece>,
    /// Parte da tabela que já foi gravada.
    len: u64,
}

impl Table {
    /// Acha todos os pedaços da tabela.
    ///
    /// O primeiro registro descreve a própria tabela. Se ela estiver muito
    /// fragmentada, a descrição continua em outros registros, que o NTFS põe
    /// sempre em um pedaço já descrito.
    pub(crate) fn open(source: &impl Source) -> Result<Self, MftError> {
        let mut buffer = Buffer::new(ALIGN);
        source.read_at(0, buffer.slice(ALIGN))?;
        let boot = Boot::parse(buffer.slice(ALIGN))?;
        source.read_at(boot.mft_offset, buffer.slice(ALIGN))?;
        let record = Record::parse(buffer.slice(boot.record_size as usize))?;
        let mut table = Self {
            boot,
            pieces: Vec::new(),
            len: 0,
        };
        if !record.in_use() || record.base().is_some() {
            return Err(MftError::Inconsistent);
        }
        table.add_pieces(&record)?;

        let mut next = 1;
        while table.covered()? < table.len {
            if next * u64::from(boot.record_size) >= table.covered()? {
                return Err(MftError::Inconsistent);
            }
            let bytes = table.read_record(source, next, &mut buffer)?;
            if let Ok(record) = Record::parse(bytes)
                && record.in_use()
                && record.base().is_some_and(|base| base.index() == 0)
            {
                table.add_pieces(&record)?;
            }
            next += 1;
        }
        Ok(table)
    }

    fn add_pieces(&mut self, record: &Record<'_>) -> Result<(), MftError> {
        let cluster = u64::from(self.boot.cluster_size);
        for attribute in record.attributes() {
            let attribute = attribute?;
            if attribute.kind != Kind::DATA || !attribute.name.is_empty() {
                continue;
            }
            let Body::NonResident(extent) = attribute.body else {
                return Err(MftError::Inconsistent);
            };
            self.len = self.len.max(extent.initialized);
            let mut first = extent.first_cluster;
            for run in runs(extent.runs) {
                let run = run?;
                let piece = || {
                    Some(Piece {
                        at: first.checked_mul(cluster)?,
                        disk: run.start?.checked_mul(cluster)?,
                        len: run.clusters.checked_mul(cluster)?,
                    })
                };
                let piece = piece().ok_or(MftError::Inconsistent)?;
                let end = piece.disk.checked_add(piece.len);
                if end.is_none_or(|end| end > self.boot.volume_size) {
                    return Err(MftError::Inconsistent);
                }
                self.pieces.push(piece);
                first = first
                    .checked_add(run.clusters)
                    .ok_or(MftError::Inconsistent)?;
            }
        }
        self.pieces.sort_unstable_by_key(|piece| piece.at);
        Ok(())
    }

    /// Até onde os pedaços conhecidos descrevem a tabela sem falhas.
    fn covered(&self) -> Result<u64, MftError> {
        let mut end = 0;
        for piece in &self.pieces {
            if piece.at < end {
                return Err(MftError::Inconsistent);
            }
            if piece.at > end {
                break;
            }
            end += piece.len;
        }
        Ok(end)
    }

    pub(super) fn boot(&self) -> &Boot {
        &self.boot
    }

    /// Bytes que já foram gravados.
    pub(super) fn len(&self) -> u64 {
        self.len
    }

    /// Quantidade de registros.
    pub(super) fn records(&self) -> u64 {
        self.len / u64::from(self.boot.record_size)
    }

    /// Posição no volume de um byte da tabela.
    pub(super) fn position(&self, at: u64) -> u64 {
        let piece = self.pieces[self.piece_with(at)];
        piece.disk + (at - piece.at)
    }

    fn piece_with(&self, at: u64) -> usize {
        self.pieces
            .partition_point(|piece| piece.at <= at)
            .saturating_sub(1)
    }

    /// Lê uma parte da tabela, mesmo que ela esteja espalhada pelo disco.
    /// `at` é múltiplo de [`ALIGN`], e a parte precisa estar na tabela.
    pub(super) fn read(
        &self,
        source: &impl Source,
        mut at: u64,
        mut buffer: &mut [u8],
    ) -> io::Result<()> {
        let mut index = self.piece_with(at);
        while !buffer.is_empty() {
            let Some(piece) = self.pieces.get(index) else {
                return Err(io::ErrorKind::UnexpectedEof.into());
            };
            let inside = at - piece.at;
            let len = usize::try_from(piece.len - inside)
                .unwrap_or(usize::MAX)
                .min(buffer.len());
            let (now, rest) = buffer.split_at_mut(len);
            source.read_at(piece.disk + inside, now)?;
            buffer = rest;
            at += len as u64;
            index += 1;
        }
        Ok(())
    }

    /// Lê um só registro.
    pub(super) fn read_record<'a>(
        &self,
        source: &impl Source,
        index: u64,
        buffer: &'a mut Buffer,
    ) -> io::Result<&'a mut [u8]> {
        let size = self.boot.record_size as usize;
        let at = index * size as u64;
        let start = at - at % ALIGN as u64;
        self.read(source, start, buffer.slice(self.read_len(start, ALIGN)))?;
        Ok(&mut buffer.slice(ALIGN)[(at - start) as usize..][..size])
    }

    /// Quanto ler a partir de `at` para ter `len` bytes, sem passar do fim dos
    /// pedaços.
    pub(super) fn read_len(&self, at: u64, len: usize) -> usize {
        let end = self.pieces.last().map_or(0, |piece| piece.at + piece.len);
        usize::try_from(end - at).unwrap_or(usize::MAX).min(len)
    }
}
