//! Lixeira do sistema.

use crate::{
    Guard, Outcome, Progress, Reason,
    plan::{Planned, is_gone},
};
use std::{
    io,
    path::Path,
    process::{Command, Stdio},
};

#[cfg(test)]
mod tests;

/// Leva cada item à Lixeira. Uma pasta vai inteira ou não vai.
pub(crate) fn move_all(items: &[Planned], guard: &Guard, progress: &Progress) -> Vec<Outcome> {
    with_bin(|bin| {
        let mut outcomes = Vec::with_capacity(items.len());
        for (index, planned) in items.iter().enumerate() {
            progress.begin(index);
            outcomes.push(match move_one(planned, bin, guard, progress) {
                Ok(()) => Outcome::gone(planned.item.clone()),
                Err(reason) => Outcome::left(planned.item.clone(), reason),
            });
        }
        outcomes
    })
}

fn move_one(
    planned: &Planned,
    bin: &Bin,
    guard: &Guard,
    progress: &Progress,
) -> Result<(), Reason> {
    if progress.is_stopped() {
        return Err(Reason::Stopped);
    }
    // A pasta iria com o disco dentro, e esvaziar a Lixeira poderia alcançá-lo.
    if planned.contents.as_ref().is_some_and(|c| c.has_mount) {
        return Err(Reason::Protected);
    }
    let folder = planned.hold(guard)?;
    let path = planned.path();
    if let Some(contents) = &planned.contents
        && !contents.covers(&path, progress)?
    {
        return Err(Reason::Changed);
    }
    let result = bin.take(&path);
    // O que vale é o disco, e não o que o sistema respondeu.
    if is_gone(&folder, &planned.name) {
        progress.add(planned.files(), planned.bytes());
        Ok(())
    } else {
        Err(result.err().unwrap_or(Reason::Failed(0)))
    }
}

#[cfg(windows)]
use crate::sys::recycle::Bin;

/// A Lixeira do Windows pede uma thread só para ela.
#[cfg(windows)]
fn with_bin<T: Send>(work: impl FnOnce(&Bin) -> T + Send) -> T {
    std::thread::scope(|scope| {
        let thread = scope.spawn(|| work(&Bin::open()));
        match thread.join() {
            Ok(done) => done,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    })
}

#[cfg(unix)]
fn with_bin<T>(work: impl FnOnce(&Bin) -> T) -> T {
    work(&Bin)
}

/// A Lixeira pelo comando `gio`, que vem com quase toda área de trabalho.
#[cfg(unix)]
pub(crate) struct Bin;

#[cfg(unix)]
impl Bin {
    fn take(&self, path: &Path) -> Result<(), Reason> {
        let status = quiet(Command::new("gio").args(["trash", "--"]).arg(path)).status();
        match status {
            Ok(status) if status.success() => Ok(()),
            Ok(status) => Err(Reason::Failed(status.code().unwrap_or_default())),
            Err(_) => Err(Reason::NoTrash),
        }
    }
}

/// Indica se este computador tem uma Lixeira que o Hectare sabe usar.
#[must_use]
pub fn has_trash() -> bool {
    cfg!(windows)
        || quiet(Command::new("gio").args(["help", "trash"]))
            .status()
            .is_ok_and(|status| status.success())
}

/// Abre a Lixeira do sistema.
///
/// # Errors
///
/// Falha se o programa que a mostra não abrir.
pub fn open_trash() -> io::Result<()> {
    let mut command = if cfg!(windows) {
        let windows = std::env::var_os("SystemRoot").ok_or(io::ErrorKind::NotFound)?;
        let mut command = Command::new(Path::new(&windows).join("explorer.exe"));
        command.arg("shell:RecycleBinFolder");
        command
    } else {
        let mut command = Command::new("gio");
        command.args(["open", "trash:///"]);
        command
    };
    // O programa fica aberto. Ninguém espera por ele.
    quiet(&mut command).spawn().map(drop)
}

fn quiet(command: &mut Command) -> &mut Command {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
}
