//! Escolhe como varrer.

#[cfg(any(windows, test, fuzzing))]
use crate::mft::MftError;
#[cfg(any(windows, test, fuzzing))]
use hectare_ntfs::NtfsError;
#[cfg(any(windows, test, fuzzing))]
use std::io;
use thiserror::Error;

/// Jeito de varrer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Engine {
    /// A MFT, quando a pasta escolhida é um volume NTFS inteiro e há
    /// permissão. Nos outros casos, pasta por pasta.
    #[default]
    Auto,
    /// Pasta por pasta. Funciona em qualquer lugar.
    Folders,
    /// A MFT, a tabela de arquivos do NTFS, lida direto do disco. Lê a tabela
    /// inteira mesmo para uma pasta só, e exige administrador.
    Mft,
}

/// Como a varredura foi feita.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UsedEngine {
    /// Pasta por pasta.
    Folders,
    /// Pela MFT.
    Mft,
}

/// Motivo pelo qual a MFT não foi usada.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Error)]
pub enum FallbackReason {
    /// Só funciona em discos locais do Windows.
    #[error("a leitura da MFT só existe em discos locais do Windows")]
    Unsupported,
    /// O volume tem outro sistema de arquivos.
    #[error("o disco não é NTFS")]
    NotNtfs,
    /// Ler o disco direto exige ser administrador.
    #[error("ler a MFT exige administrador")]
    Denied,
    /// A pessoa não deu a permissão que o Windows pediu.
    #[error("a permissão de administrador foi recusada")]
    Refused,
    /// O processo auxiliar não começou, parou ou não respondeu. Traz o código
    /// do sistema, quando existe.
    #[error("o processo auxiliar falhou (código {})", .0.unwrap_or(0))]
    Helper(Option<i32>),
    /// O disco não pôde ser lido. Traz o código do sistema, quando existe.
    #[error("o disco não pôde ser lido diretamente (código {})", .0.unwrap_or(0))]
    Read(Option<i32>),
    /// A tabela está danificada ou usa algo que o Hectare não conhece.
    #[error("a tabela de arquivos do disco está inconsistente")]
    Inconsistent,
}

#[cfg(any(windows, test, fuzzing))]
impl From<MftError> for FallbackReason {
    fn from(error: MftError) -> Self {
        match error {
            MftError::Read(error) => Self::from_read(&error),
            MftError::Ntfs(NtfsError::NotNtfs) => Self::NotNtfs,
            // Dados estragados também podem passar dos limites da árvore. Se o
            // disco for mesmo grande demais, a outra varredura dirá.
            _ => Self::Inconsistent,
        }
    }
}

#[cfg(any(windows, test, fuzzing))]
impl FallbackReason {
    pub(crate) fn from_read(error: &io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::PermissionDenied => Self::Denied,
            _ => Self::Read(error.raw_os_error()),
        }
    }
}

#[cfg(windows)]
pub(crate) use windows::{read_volume, scan_mft};

#[cfg(windows)]
mod windows {
    use super::{Engine, FallbackReason, UsedEngine};
    use crate::{
        Control, Issues, Media, Options,
        follow::Target,
        helper::{self, Job},
        mft::{self, MftError, Request, Sink, Table, TreeSink},
        sys::windows::{
            raw_volume::{self, RawVolume},
            volume::media,
        },
    };
    use hectare_core::Tree;
    use hectare_ntfs::FileRef;
    use std::{
        fs, io,
        path::Path,
        sync::mpsc::{self, RecvTimeoutError},
        thread,
        time::Duration,
    };

    /// De quanto em quanto tempo ver se a varredura foi cancelada.
    const CHECK: Duration = Duration::from_millis(10);

    /// Tenta varrer pela MFT. Devolve `Ok(None)` se não for o caso de tentar.
    pub(crate) fn scan_mft(
        options: &Options,
        target: Target<'_>,
        opened: &Path,
    ) -> Result<Option<(Tree, Issues)>, FallbackReason> {
        if options.engine == Engine::Folders {
            return Ok(None);
        }
        // O caminho de verdade, sem links nem letras emprestadas.
        let place = fs::canonicalize(opened).map(|path| (local_drive(&path), path));
        let (drive, path) = match place {
            Ok((Some(drive), path)) => (drive, path),
            _ if options.engine == Engine::Auto => return Ok(None),
            _ => return Err(FallbackReason::Unsupported),
        };
        if options.engine == Engine::Auto && path.parent().is_some() {
            return Ok(None);
        }
        let dir = raw_volume::ntfs_dir(&path).map_err(|error| FallbackReason::from_read(&error))?;
        let job = Job {
            drive,
            dir: dir.ok_or(FallbackReason::NotNtfs)?,
            // Cabe: são no máximo 32.
            threads: options.thread_count() as u8,
        };
        let result = match RawVolume::open(drive) {
            Ok(volume) => scan_here(volume, &job, target),
            Err(error) if options.elevate && error.kind() == io::ErrorKind::PermissionDenied => {
                helper::scan(&job, target, helper::GRACE, helper::elevate)
            }
            Err(error) => Err(FallbackReason::from_read(&error)),
        };
        // Se falhou, a outra varredura começa do zero.
        result.map(Some).inspect_err(|_| target.control.restart())
    }

    /// Lê o volume e monta a árvore, tudo neste processo.
    fn scan_here(
        volume: RawVolume,
        job: &Job,
        target: Target<'_>,
    ) -> Result<(Tree, Issues), FallbackReason> {
        target.control.use_engine(UsedEngine::Mft);
        let mut sink = TreeSink::new(target)?;
        let damaged = read_volume(volume, job, target.control, &mut sink)?;
        Ok(mft::finish(sink, damaged)?)
    }

    /// Lê a tabela do volume e entrega os itens. Devolve quantos registros não
    /// puderam ser interpretados.
    pub(crate) fn read_volume(
        volume: RawVolume,
        job: &Job,
        control: &Control,
        sink: &mut impl Sink,
    ) -> Result<u64, MftError> {
        let request = Request {
            dir: FileRef::from_raw(job.dir),
            in_order: media(&format!("{}:\\", job.drive)) == Media::Hdd,
            threads: job.threads.into(),
        };
        match find_table(volume, control)? {
            Some((volume, table)) => mft::scan(&volume, &table, &request, control, sink),
            // Foi cancelada antes de haver o que entregar.
            None => Ok(0),
        }
    }

    /// Acha a tabela do volume. Devolve `None` se a varredura foi cancelada
    /// antes.
    ///
    /// Em um disco em uso, o Windows chega a levar quase um segundo para
    /// entregar a primeira parte da tabela, e o resto vem rápido. Esse começo
    /// fica em outra thread para que cancelar não precise esperar. Nesse caso,
    /// ela termina sozinha e fecha o volume.
    fn find_table(
        volume: RawVolume,
        control: &Control,
    ) -> Result<Option<(RawVolume, Table)>, MftError> {
        let (sender, receiver) = mpsc::channel();
        thread::Builder::new().spawn(move || {
            let table = Table::open(&volume);
            // Só falha se ninguém mais espera.
            _ = sender.send(table.map(|table| (volume, table)));
        })?;
        loop {
            match receiver.recv_timeout(CHECK) {
                Ok(found) => return found.map(Some),
                Err(RecvTimeoutError::Timeout) if control.is_cancelled() => return Ok(None),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err(MftError::Inconsistent),
            }
        }
    }

    /// Letra do disco de um caminho no formato `\\?\C:\`.
    fn local_drive(path: &Path) -> Option<char> {
        use std::path::{Component, Prefix};
        match path.components().next()? {
            Component::Prefix(prefix) => match prefix.kind() {
                Prefix::VerbatimDisk(letter) => Some(letter.into()),
                _ => None,
            },
            _ => None,
        }
    }
}
