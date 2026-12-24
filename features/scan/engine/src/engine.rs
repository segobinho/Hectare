//! Escolhe como varrer.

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
    /// O disco não pôde ser lido. Traz o código do sistema, quando existe.
    #[error("o disco não pôde ser lido diretamente (código {})", .0.unwrap_or(0))]
    Read(Option<i32>),
    /// A tabela está danificada ou usa algo que o Hectare não conhece.
    #[error("a tabela de arquivos do disco está inconsistente")]
    Inconsistent,
}

#[cfg(windows)]
pub(crate) use windows::scan_mft;

#[cfg(windows)]
mod windows {
    use super::{Engine, FallbackReason};
    use crate::{
        Control, Issues, Media,
        mft::{self, MftError, Request, Table},
        sys::windows::{raw_volume::RawVolume, volume::media},
    };
    use hectare_core::Tree;
    use hectare_ntfs::NtfsError;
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
        engine: Engine,
        (shown, opened): (&Path, &Path),
        threads: usize,
        control: &Control,
    ) -> Result<Option<(Tree, Issues)>, FallbackReason> {
        if engine == Engine::Folders {
            return Ok(None);
        }
        // O caminho de verdade, sem links nem letras emprestadas.
        let place = fs::canonicalize(opened).map(|path| (local_drive(&path), path));
        let (drive, path) = match place {
            Ok((Some(drive), path)) => (drive, path),
            _ if engine == Engine::Auto => return Ok(None),
            _ => return Err(FallbackReason::Unsupported),
        };
        if engine == Engine::Auto && path.parent().is_some() {
            return Ok(None);
        }
        let volume = RawVolume::open(drive, &path).map_err(|error| reason(&error))?;
        let Some(volume) = volume else {
            return Err(FallbackReason::NotNtfs);
        };
        let request = Request {
            shown,
            dir: volume.dir(),
            in_order: media(&format!("{drive}:\\")) == Media::Hdd,
            threads,
        };
        let result = find_table(volume, control).and_then(|found| match found {
            Some((volume, table)) => mft::scan(&volume, &table, &request, control),
            None => mft::nothing(shown),
        });
        result.map(Some).map_err(|error| {
            // A outra varredura começa do zero.
            control.restart();
            match error {
                MftError::Read(error) => reason(&error),
                MftError::Ntfs(NtfsError::NotNtfs) => FallbackReason::NotNtfs,
                // Dados estragados também podem passar dos limites da árvore. Se o
                // disco for mesmo grande demais, a outra varredura dirá.
                _ => FallbackReason::Inconsistent,
            }
        })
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

    fn reason(error: &io::Error) -> FallbackReason {
        match error.kind() {
            io::ErrorKind::PermissionDenied => FallbackReason::Denied,
            _ => FallbackReason::Read(error.raw_os_error()),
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
