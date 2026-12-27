//! Lê a MFT em um processo separado, o único que recebe poder de
//! administrador.
//!
//! O auxiliar é este mesmo programa, aberto de outro jeito. Ele aceita um único
//! pedido, envia os itens e termina. As ameaças consideradas estão em
//! `features/scan/docs/seguranca-do-auxiliar.md`.

mod client;
mod protocol;
mod server;

#[cfg(test)]
mod tests;

#[cfg(windows)]
pub(crate) use protocol::Job;

#[cfg(windows)]
pub(crate) use windows::{GRACE, elevate, run_if_asked, scan};

/// Trata bytes quaisquer como se viessem do outro processo.
#[cfg(fuzzing)]
pub(crate) fn fuzz(data: &[u8]) {
    use crate::{Control, follow::Target, ignored::Ignored};
    use std::path::Path;

    _ = protocol::Incoming::new(data).order();
    let control = Control::new();
    let mut incoming = protocol::Incoming::new(data);
    let target = Target {
        shown: Path::new("/disco"),
        ignored: &Ignored::none(),
        control: &control,
        updatable: false,
    };
    if let Ok((tree, _)) = client::receive(&mut incoming, target) {
        assert!(tree.memory().slots <= data.len() + 1);
    }
}

#[cfg(windows)]
mod windows {
    use super::{
        Job,
        client::{self, lost},
        protocol::{self, Incoming, Order, Reply},
        server,
    };
    use crate::{
        Control, FallbackReason, Issues, UsedEngine,
        engine::read_volume,
        follow::Target,
        mft::{self, MftError, TreeSink},
        sys::windows::{elevate as system, pipe::Pipe, process, raw_volume::RawVolume},
    };
    use hectare_core::Tree;
    use std::{
        cell::Cell,
        ffi::OsString,
        io,
        os::windows::io::OwnedHandle,
        process::ExitCode,
        sync::{
            Arc, Mutex,
            mpsc::{self, RecvTimeoutError},
        },
        thread,
        time::{Duration, Instant},
    };

    /// Primeiro argumento de quem é aberto como auxiliar. Depois vêm o nome do
    /// canal e o número do processo que o criou.
    const ASKED: &str = "--hectare-helper";

    /// De quanto em quanto tempo ver se a varredura foi cancelada.
    const CHECK: Duration = Duration::from_millis(10);
    /// Quanto o outro lado tem para começar a conversa. É muito porque um
    /// antivírus pode examinar o programa antes.
    const START: Duration = Duration::from_secs(30);
    /// Quanto esperar o auxiliar depois de um cancelamento.
    pub(crate) const GRACE: Duration = Duration::from_millis(100);

    /// Pede a permissão e abre o auxiliar.
    pub(crate) fn elevate(name: &str) -> io::Result<OwnedHandle> {
        // Só números e letras, então nada precisa de aspas.
        system::run_as_admin(&format!("{ASKED} {name} {}", std::process::id()))
    }

    /// Varre com o auxiliar. `launch` recebe o nome do canal e abre o processo.
    ///
    /// Depois de um cancelamento, o auxiliar tem `grace` para enviar o que leu.
    pub(crate) fn scan(
        job: &Job,
        target: Target<'_>,
        grace: Duration,
        launch: impl FnOnce(&str) -> io::Result<OwnedHandle> + Send + 'static,
    ) -> Result<(Tree, Issues), FallbackReason> {
        let control = target.control;
        let failed = |error: io::Error| lost(&error);
        let nothing = || Ok(mft::finish(TreeSink::new(target)?, 0)?);
        let (pipe, name) = Pipe::create().map_err(failed)?;
        let Some(helper) = start(launch, name, control)? else {
            return nothing();
        };

        let started = Instant::now();
        let mut wait =
            || !control.is_cancelled() && started.elapsed() < START && process::is_running(&helper);
        match pipe.accept(&mut wait) {
            Ok(()) => {}
            Err(_) if control.is_cancelled() => return nothing(),
            Err(error) => return Err(lost(&error)),
        }
        // Uma proteção a mais: quem se conectou é o processo que foi aberto.
        if pipe.client().map_err(failed)? != process::id(&helper).map_err(failed)? {
            return Err(FallbackReason::Helper(None));
        }

        let cancelled_at = Cell::new(None);
        let greeted = Cell::new(false);
        let mut incoming = Incoming::new(pipe.during(|| {
            if !control.is_cancelled() {
                return greeted.get() || started.elapsed() < START;
            }
            let since = cancelled_at.get().unwrap_or_else(|| {
                let now = Instant::now();
                cancelled_at.set(Some(now));
                // Se falhar, o auxiliar já terminou.
                _ = protocol::send_cancel(&mut pipe.during(|| now.elapsed() < grace));
                now
            });
            since.elapsed() < grace
        }));
        match incoming.reply() {
            Ok(Reply::Hello) => {
                greeted.set(true);
                control.use_engine(UsedEngine::Mft);
            }
            Ok(_) => return Err(FallbackReason::Helper(None)),
            Err(_) if control.is_cancelled() => return nothing(),
            Err(error) => return Err(lost(&error)),
        }
        let mut output = pipe.during(|| started.elapsed() < START);
        match protocol::send_job(&mut output, job) {
            Err(_) if control.is_cancelled() => return nothing(),
            sent => sent.map_err(failed)?,
        }
        client::receive(&mut incoming, target)
        // O canal fecha aqui, e o auxiliar termina se ainda estiver aberto.
    }

    /// Abre o auxiliar em outra thread, porque a pergunta do Windows espera a
    /// pessoa. Devolve `None` se a varredura foi cancelada antes da resposta.
    /// Nesse caso, um auxiliar que ainda seja permitido não acha o canal e
    /// termina.
    fn start(
        launch: impl FnOnce(&str) -> io::Result<OwnedHandle> + Send + 'static,
        name: String,
        control: &Control,
    ) -> Result<Option<OwnedHandle>, FallbackReason> {
        let (sender, receiver) = mpsc::channel();
        let ask = move || {
            // Só falha se ninguém mais espera.
            _ = sender.send(launch(&name));
        };
        let thread = thread::Builder::new().spawn(ask);
        thread.map_err(|error| lost(&error))?;
        loop {
            match receiver.recv_timeout(CHECK) {
                Ok(Ok(helper)) => return Ok(Some(helper)),
                Ok(Err(error)) if system::was_refused(&error) => {
                    return Err(FallbackReason::Refused);
                }
                Ok(Err(error)) => return Err(lost(&error)),
                Err(RecvTimeoutError::Timeout) if control.is_cancelled() => return Ok(None),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err(FallbackReason::Helper(None)),
            }
        }
    }

    /// Faz o papel do auxiliar se os argumentos do programa pedirem.
    pub(crate) fn run_if_asked(mut arguments: impl Iterator<Item = OsString>) -> Option<ExitCode> {
        if arguments.next()? != ASKED {
            return None;
        }
        let name = arguments.next().and_then(|name| name.into_string().ok());
        let parent = arguments.next().and_then(|id| id.to_str()?.parse().ok());
        let (Some(name), Some(parent), None) = (name, parent, arguments.next()) else {
            return Some(ExitCode::FAILURE);
        };
        // Ninguém vê a saída deste processo. Quem abriu percebe pelo canal.
        let result = answer(&name, parent, |job, control, output| {
            let volume = RawVolume::open(job.drive).map_err(MftError::Read)?;
            read_volume(volume, job, control, output)
        });
        Some(if result.is_ok() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        })
    }

    /// Saída do auxiliar para os itens.
    pub(super) type Output<'a, 'b> =
        protocol::Outgoing<server::Shared<'a, crate::sys::windows::pipe::During<'b, Forever>>>;
    type Forever = fn() -> bool;

    /// Atende a um pedido e termina.
    pub(super) fn answer(
        name: &str,
        parent: u32,
        work: impl FnOnce(&Job, &Control, &mut Output<'_, '_>) -> Result<u64, MftError>,
    ) -> io::Result<()> {
        let pipe = Arc::new(Pipe::connect(name)?);
        if pipe.server()? != parent {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let started = Instant::now();
        let mut early = pipe.during(|| started.elapsed() < START);
        protocol::send_hello(&mut early)?;
        let Order::Job(job) = Incoming::new(early).order()? else {
            // Cancelou antes de pedir.
            return Ok(());
        };

        let control = Arc::new(Control::new());
        let listener = (Arc::clone(&pipe), Arc::clone(&control));
        thread::Builder::new().spawn(move || {
            let (pipe, control) = listener;
            let mut incoming = Incoming::new(pipe.during(|| true));
            while matches!(incoming.order(), Ok(Order::Cancel)) {
                control.cancel();
            }
            // O Hectare fechou o canal ou enviou algo sem sentido. Não há mais
            // para quem trabalhar, mesmo que uma leitura esteja presa.
            std::process::exit(1);
        })?;
        let forever: Forever = || true;
        let output = Mutex::new(pipe.during(forever));
        server::serve(&output, &control, |output| work(&job, &control, output))
    }
}
