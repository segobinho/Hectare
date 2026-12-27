use std::io;

/// Por que um item ficou onde estava.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reason {
    /// É um lugar protegido, ou contém um.
    Protected,
    /// Não é mais o que foi lido ou confirmado.
    Changed,
    /// Já não existe.
    Missing,
    /// Outro programa está usando.
    InUse,
    /// O sistema não deixou.
    Denied,
    /// É grande demais para a Lixeira.
    TooBigForTrash,
    /// O lugar não tem Lixeira.
    NoTrash,
    /// A Lixeira não aceita o nome ou o caminho.
    BadNameForTrash,
    /// A pessoa parou a limpeza.
    Stopped,
    /// Outro erro do sistema, com o código dele.
    Failed(i32),
}

impl From<io::Error> for Reason {
    fn from(error: io::Error) -> Self {
        // Arquivo aberto, ou parte dele travada por outro programa.
        #[cfg(windows)]
        const BUSY: [i32; 2] = [32, 33];
        #[cfg(unix)]
        const BUSY: [i32; 2] = [
            rustix::io::Errno::BUSY.raw_os_error(),
            rustix::io::Errno::TXTBSY.raw_os_error(),
        ];
        let code = error.raw_os_error();
        match error.kind() {
            _ if code.is_some_and(|code| BUSY.contains(&code)) => Self::InUse,
            io::ErrorKind::NotFound => Self::Missing,
            io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => Self::Denied,
            // Algo entrou na pasta depois da conferência.
            io::ErrorKind::DirectoryNotEmpty | io::ErrorKind::NotADirectory => Self::Changed,
            _ => Self::Failed(code.unwrap_or_default()),
        }
    }
}
