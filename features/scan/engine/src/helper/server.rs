//! Lado do auxiliar: faz o trabalho e envia os itens.

use super::protocol::{Outgoing, send_done, send_failed, send_progress};
use crate::{Control, FallbackReason, mft::MftError};
use std::{
    io::{self, Write},
    sync::{
        Mutex, PoisonError,
        mpsc::{self, RecvTimeoutError},
    },
    thread,
    time::Duration,
};

/// Intervalo entre dois avisos de andamento.
const PROGRESS: Duration = Duration::from_millis(50);

/// Faz `work`, que envia os itens, e avisa como terminou.
///
/// Só falha se o Hectare não puder ser avisado.
pub(crate) fn serve<W: Write + Send>(
    output: &Mutex<W>,
    control: &Control,
    work: impl FnOnce(&mut Outgoing<Shared<'_, W>>) -> Result<u64, MftError>,
) -> io::Result<()> {
    let result = thread::scope(|scope| {
        let (done, finished) = mpsc::channel::<()>();
        scope.spawn(move || {
            while finished.recv_timeout(PROGRESS) == Err(RecvTimeoutError::Timeout) {
                let progress = control.progress();
                let disk = progress.disk.bytes();
                // Se falhar, quem envia os itens também percebe.
                _ = send_progress(&mut Shared(output), progress.items, disk);
            }
        });
        let mut outgoing = Outgoing::new(Shared(output));
        let result = work(&mut outgoing);
        let result = result.and_then(|damaged| outgoing.flush().map(|()| damaged));
        drop(done);
        result
    });
    match result {
        Ok(damaged) => send_done(&mut Shared(output), damaged),
        Err(MftError::Sink(error)) => Err(error),
        Err(error) => send_failed(&mut Shared(output), FallbackReason::from(error)),
    }
}

/// Saída usada por mais de uma thread. Cada mensagem vai inteira em um
/// `write_all`, então elas não se misturam.
#[derive(Debug)]
pub(crate) struct Shared<'a, W>(&'a Mutex<W>);

impl<W: Write> Write for Shared<'_, W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.write_all(bytes).map(|()| bytes.len())
    }

    fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        let mut output = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        output.write_all(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
