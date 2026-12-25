//! Canal entre dois processos do mesmo computador.

use super::calls;
use std::{
    fs::{File, OpenOptions},
    hash::{BuildHasher, RandomState},
    io::{self, Read, Write},
    os::windows::fs::OpenOptionsExt,
};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_OVERLAPPED, SECURITY_IDENTIFICATION};

/// Quem pode usar o canal: quem o criou (`OW`) e os administradores (`BA`), que
/// é o que o auxiliar é. O `P` descarta permissões herdadas.
const ACCESS: &str = "D:P(A;;GRGW;;;OW)(A;;GRGW;;;BA)";

/// Um lado do canal.
#[derive(Debug)]
pub(crate) struct Pipe(File);

impl Pipe {
    /// Cria um canal para uma única conexão. Devolve também o nome dele.
    pub(crate) fn create() -> io::Result<(Self, String)> {
        // As chaves vêm do gerador de números aleatórios do sistema. O nome só
        // dificulta que alguém ocupe o lugar antes: se ocupar, a criação falha.
        let random = || RandomState::new().hash_one(0);
        let name = format!("{:016x}{:016x}", random(), random());
        let pipe = calls::create_pipe(&path(&name), ACCESS)?;
        Ok((Self(pipe), name))
    }

    /// Espera o outro lado se conectar, enquanto `wait` permitir.
    pub(crate) fn accept(&self, wait: &mut dyn FnMut() -> bool) -> io::Result<()> {
        calls::accept_pipe(&self.0, wait)
    }

    /// Conecta-se a um canal que já existe.
    pub(crate) fn connect(name: &str) -> io::Result<Self> {
        // O nome vem de fora. Sem esta conferência, um administrador poderia
        // ser levado a abrir qualquer arquivo ou endereço da rede.
        if name.len() != 32 || !name.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        // Quem criou o canal pode saber quem se conectou, mas não agir em nome
        // dele.
        let pipe = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(FILE_FLAG_OVERLAPPED)
            .security_qos_flags(SECURITY_IDENTIFICATION)
            .open(path(name))?;
        Ok(Self(pipe))
    }

    /// Número do processo que se conectou.
    pub(crate) fn client(&self) -> io::Result<u32> {
        calls::pipe_client(&self.0)
    }

    /// Número do processo que criou o canal.
    pub(crate) fn server(&self) -> io::Result<u32> {
        calls::pipe_server(&self.0)
    }

    /// Usa o canal enquanto `wait` permitir. Ela é chamada antes de cada
    /// operação e, durante a espera, a cada 10 ms.
    pub(crate) const fn during<F: FnMut() -> bool>(&self, wait: F) -> During<'_, F> {
        During { pipe: self, wait }
    }
}

fn path(name: &str) -> String {
    format!(r"\\.\pipe\hectare-{name}")
}

/// Um canal que desiste quando a condição deixa de valer.
#[derive(Debug)]
pub(crate) struct During<'a, F> {
    pipe: &'a Pipe,
    wait: F,
}

impl<F: FnMut() -> bool> Read for During<'_, F> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        calls::read_at(&self.pipe.0, 0, buffer, &mut self.wait)
    }
}

impl<F: FnMut() -> bool> Write for During<'_, F> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        calls::write(&self.pipe.0, bytes, &mut self.wait)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
