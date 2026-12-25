//! Abre este mesmo programa como administrador.

use super::calls;
use std::{env, io, os::windows::io::OwnedHandle};

/// Mostra a pergunta do Windows e espera a resposta. Se a pessoa permitir,
/// devolve o processo, que não tem janela.
///
/// `parameters` não pode ter nada que venha de fora, porque o Windows recebe
/// tudo em um texto só.
pub(crate) fn run_as_admin(parameters: &str) -> io::Result<OwnedHandle> {
    let program = env::current_exe()?;
    calls::run_as_admin(program.as_os_str(), parameters.as_ref())
}

/// Indica se a pessoa recusou.
pub(crate) fn was_refused(error: &io::Error) -> bool {
    use windows_sys::Win32::Foundation::ERROR_CANCELLED;
    error.raw_os_error() == Some(ERROR_CANCELLED as i32)
}
