//! Hectare no terminal.

#![forbid(unsafe_code)]

mod args;
mod compare;
mod report;
mod search;

use args::{Args, Command, HowArgs, ScanArgs, SearchArgs, VolumesArgs};
use clap::Parser;
use hectare_core::Completeness;
use hectare_scan::{Control, Options, Scan, ScanError, run_helper, scan, volumes};
use std::{
    error::Error,
    io::{self, IsTerminal, Write},
    path::Path,
    process::ExitCode,
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

/// Intervalo entre duas atualizações do progresso.
const REFRESH: Duration = Duration::from_millis(100);

/// Parte do disco não pôde ser lida.
const INCOMPLETE: u8 = 3;

fn main() -> ExitCode {
    // O Windows abre este mesmo programa como auxiliar. Vem antes de tudo.
    if let Some(code) = run_helper() {
        return code;
    }
    let result = match Args::parse().command {
        Command::Scan(args) => show_scan(&args),
        Command::Search(args) => show_search(&args),
        Command::Save(args) => compare::save(&args),
        Command::Diff(args) => compare::diff(&args),
        Command::Volumes(args) => show_volumes(&args),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(INCOMPLETE),
        Err(error) => {
            // Quem lê a saída pode fechá-la antes do fim, como faz o `head`.
            let closed = error.downcast_ref::<io::Error>();
            if closed.is_some_and(|error| error.kind() == io::ErrorKind::BrokenPipe) {
                return ExitCode::SUCCESS;
            }
            eprintln!("erro: {}", describe(error.as_ref()));
            ExitCode::FAILURE
        }
    }
}

/// Varre e mostra. Devolve se tudo pôde ser lido.
fn show_scan(args: &ScanArgs) -> Result<bool, Box<dyn Error>> {
    let start = Instant::now();
    let scan = scan_with_progress(&args.read.path, &args.read.how)?;
    let elapsed = start.elapsed();
    let mut output = io::stdout().lock();
    if args.json {
        report::write_json(&mut output, &scan, args.top, elapsed)?;
    } else {
        report::write_text(&mut output, &scan, args.top, elapsed)?;
    }
    output.flush()?;
    Ok(is_complete(&scan))
}

/// Varre e procura. Devolve se tudo pôde ser lido.
fn show_search(args: &SearchArgs) -> Result<bool, Box<dyn Error>> {
    let scan = scan_with_progress(&args.read.path, &args.read.how)?;
    search::run(args, &scan)?;
    Ok(is_complete(&scan))
}

fn is_complete(scan: &Scan) -> bool {
    scan.tree.root().completeness() == Completeness::Complete
}

/// Mostra os discos. O resultado sempre está completo.
fn show_volumes(args: &VolumesArgs) -> Result<bool, Box<dyn Error>> {
    let volumes = volumes()?;
    let mut output = io::stdout().lock();
    if args.json {
        report::write_volumes_json(&mut output, &volumes)?;
    } else {
        report::write_volumes_text(&mut output, &volumes)?;
    }
    output.flush()?;
    Ok(true)
}

fn scan_with_progress(path: &Path, args: &HowArgs) -> Result<Scan, ScanError> {
    let control = Control::new();
    let options = Options {
        threads: args.threads,
        engine: args.engine.into(),
        elevate: args.elevate,
        ignored: args.ignore.clone(),
        updatable: false,
    };
    if !io::stderr().is_terminal() {
        return scan(path, &options, &control);
    }
    thread::scope(|scope| {
        let (done, finished) = mpsc::channel::<()>();
        let control = &control;
        scope.spawn(move || {
            while finished.recv_timeout(REFRESH) == Err(RecvTimeoutError::Timeout) {
                // Volta ao início da linha e apaga o resto dela.
                eprint!("\r{}\x1b[K", report::progress_line(&control.progress()));
            }
            eprint!("\r\x1b[K");
        });
        let scan = scan(path, &options, control);
        drop(done);
        scan
    })
}

/// Junta o erro e as causas dele em uma linha.
fn describe(error: &dyn Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        text = format!("{text}: {error}");
        cause = error.source();
    }
    text
}
