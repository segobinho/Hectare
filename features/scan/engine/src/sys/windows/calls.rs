//! As chamadas do Windows que a biblioteca padrão não oferece.
//!
//! Todo o `unsafe` da varredura fica neste arquivo, atrás de funções seguras.

#![allow(unsafe_code, reason = "o Windows só oferece estas funções assim")]

use std::{
    ffi::{OsStr, OsString, c_void},
    fs::File,
    io,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    ptr,
};
use windows_sys::Win32::{
    Foundation::{
        ERROR_IO_PENDING, ERROR_NO_MORE_FILES, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE,
        LocalFree, WAIT_TIMEOUT,
    },
    Security::{
        Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1},
        SECURITY_ATTRIBUTES,
    },
    Storage::FileSystem::{
        FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_ID_INFO,
        FILE_INFO_BY_HANDLE_CLASS, FILE_STANDARD_INFO, FileIdExtdDirectoryInfo, FileIdInfo,
        FileStandardInfo, GetDiskFreeSpaceExW, GetDriveTypeW, GetFileInformationByHandleEx,
        GetLogicalDrives, GetVolumeInformationByHandleW, GetVolumeInformationW, PIPE_ACCESS_DUPLEX,
        ReadFile, WriteFile,
    },
    System::{
        Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize},
        IO::{CancelIoEx, DeviceIoControl, GetOverlappedResultEx, OVERLAPPED},
        Ioctl::{
            DEVICE_SEEK_PENALTY_DESCRIPTOR, IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery,
            STORAGE_PROPERTY_QUERY, StorageDeviceSeekPenaltyProperty,
        },
        Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId,
            GetNamedPipeServerProcessId, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
        },
        Threading::{CreateEventW, GetProcessId, INFINITE, WaitForSingleObject},
    },
    UI::{
        Shell::{
            SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
            ShellExecuteExW,
        },
        WindowsAndMessaging::SW_HIDE,
    },
};

/// De quanto em quanto tempo ver se ainda é para esperar, em milissegundos.
const CHECK: u32 = 10;

/// Memória que o Windows reserva para cada sentido de um canal. Cabe uma
/// mensagem inteira.
const PIPE_BUFFER: u32 = 512 << 10;

/// Maior nome de volume ou de sistema de arquivos, com o zero final.
const NAME: usize = 261;

/// Espaço para parte da lista de uma pasta.
///
/// O alinhamento é o que o Windows exige, e a lista começa sempre nele.
#[repr(C, align(8))]
pub(super) struct Buffer(pub(super) [u8; 64 << 10]);

/// Escreve em `buffer` a próxima parte da lista de uma pasta. Devolve `false`
/// quando não há mais.
pub(super) fn list(dir: &File, buffer: &mut Buffer) -> io::Result<bool> {
    // SAFETY: qualquer sequência de bytes é um `Buffer` válido.
    let result = unsafe { info(dir, FileIdExtdDirectoryInfo, buffer) };
    match result {
        Err(error) if error.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) => Ok(false),
        result => result.map(|()| true),
    }
}

/// Espaço reservado e tamanho do conteúdo de um arquivo aberto.
pub(super) fn sizes(file: &File) -> io::Result<(i64, i64)> {
    let mut found = FILE_STANDARD_INFO::default();
    // SAFETY: é a estrutura que esta classe preenche.
    unsafe { info(file, FileStandardInfo, &mut found) }?;
    Ok((found.AllocationSize, found.EndOfFile))
}

/// Lê a partir de `offset`, enquanto `wait` permitir. Devolve quantos bytes
/// vieram. Em um canal, a posição não importa.
///
/// O arquivo precisa ter sido aberto com `FILE_FLAG_OVERLAPPED`. Sem isso, o
/// Windows atende uma leitura por vez, mesmo que várias threads peçam.
pub(super) fn read_at(
    file: &File,
    offset: u64,
    buffer: &mut [u8],
    wait: &mut dyn FnMut() -> bool,
) -> io::Result<usize> {
    let (start, len) = (buffer.as_mut_ptr(), short_len(buffer));
    overlapped(file, offset, wait, |file, state| {
        // SAFETY: `buffer` tem o tamanho informado e continua emprestado até
        // `overlapped` voltar, que é depois do fim da leitura.
        unsafe { ReadFile(file, start, len, ptr::null_mut(), state) }
    })
}

/// Escreve em um canal, enquanto `wait` permitir. Devolve quantos bytes foram.
pub(super) fn write(
    pipe: &File,
    bytes: &[u8],
    wait: &mut dyn FnMut() -> bool,
) -> io::Result<usize> {
    let (start, len) = (bytes.as_ptr(), short_len(bytes));
    overlapped(pipe, 0, wait, |pipe, state| {
        // SAFETY: `bytes` tem o tamanho informado e continua emprestado até
        // `overlapped` voltar, que é depois do fim da escrita.
        unsafe { WriteFile(pipe, start, len, ptr::null_mut(), state) }
    })
}

/// Cria um canal para uma única conexão, que não pode vir da rede. Falha se já
/// houver um com este nome. `access` está na linguagem de permissões do Windows.
pub(super) fn create_pipe(path: &str, access: &str) -> io::Result<File> {
    let (path, access) = (wide(path.as_ref()), wide(access.as_ref()));
    let mut descriptor = ptr::null_mut();
    // SAFETY: `access` termina em zero, e o Windows só escreve o endereço do
    // que criar em `descriptor`.
    check(unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            access.as_ptr(),
            SDDL_REVISION_1,
            &raw mut descriptor,
            ptr::null_mut(),
        )
    })?;
    let security = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor,
        bInheritHandle: 0,
    };
    // SAFETY: `path` termina em zero, e `security` aponta para as permissões
    // criadas acima.
    let pipe = unsafe {
        CreateNamedPipeW(
            path.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED,
            PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            PIPE_BUFFER,
            PIPE_BUFFER,
            0,
            &raw const security,
        )
    };
    let result = if pipe == INVALID_HANDLE_VALUE {
        Err(io::Error::last_os_error())
    } else {
        // SAFETY: o canal acabou de ser criado, e só esta função o conhece.
        Ok(unsafe { File::from_raw_handle(pipe) })
    };
    // SAFETY: as permissões vieram do Windows, que pede para devolvê-las assim,
    // e o canal guarda uma cópia.
    unsafe { LocalFree(descriptor) };
    result
}

/// Espera alguém se conectar ao canal, enquanto `wait` permitir.
pub(super) fn accept_pipe(pipe: &File, wait: &mut dyn FnMut() -> bool) -> io::Result<()> {
    let result = overlapped(pipe, 0, wait, |pipe, state| {
        // SAFETY: `state` continua valendo até `overlapped` voltar.
        unsafe { ConnectNamedPipe(pipe, state) }
    });
    match result {
        // A conexão chegou antes da espera.
        Err(error) if error.raw_os_error() == Some(ERROR_PIPE_CONNECTED as i32) => Ok(()),
        result => result.map(drop),
    }
}

/// Processo que se conectou ao canal.
pub(super) fn pipe_client(pipe: &File) -> io::Result<u32> {
    let mut id = 0;
    // SAFETY: o canal está aberto, e o Windows só escreve em `id`.
    check(unsafe { GetNamedPipeClientProcessId(pipe.as_raw_handle(), &raw mut id) })?;
    Ok(id)
}

/// Processo que criou o canal.
pub(super) fn pipe_server(pipe: &File) -> io::Result<u32> {
    let mut id = 0;
    // SAFETY: o canal está aberto, e o Windows só escreve em `id`.
    check(unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &raw mut id) })?;
    Ok(id)
}

pub(super) fn process_id(process: &OwnedHandle) -> io::Result<u32> {
    // SAFETY: o processo está aberto.
    match unsafe { GetProcessId(process.as_raw_handle()) } {
        0 => Err(io::Error::last_os_error()),
        id => Ok(id),
    }
}

pub(super) fn is_running(process: &OwnedHandle) -> bool {
    // SAFETY: o processo está aberto, e o zero diz para não esperar.
    unsafe { WaitForSingleObject(process.as_raw_handle(), 0) == WAIT_TIMEOUT }
}

/// Pede ao Windows para abrir um programa como administrador, sem janela, e
/// espera a resposta da pessoa.
pub(super) fn run_as_admin(program: &OsStr, parameters: &OsStr) -> io::Result<OwnedHandle> {
    let (verb, program) = (wide("runas".as_ref()), wide(program));
    let parameters = wide(parameters);
    let mut request = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: verb.as_ptr(),
        lpFile: program.as_ptr(),
        lpParameters: parameters.as_ptr(),
        nShow: SW_HIDE,
        ..SHELLEXECUTEINFOW::default()
    };
    // SAFETY: o argumento reservado é nulo, como pede a documentação.
    let com = unsafe {
        CoInitializeEx(
            ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        )
    };
    // SAFETY: os três textos terminam em zero e continuam aqui até a chamada
    // voltar, e os campos que faltam são opcionais.
    let done = check(unsafe { ShellExecuteExW(&raw mut request) });
    if com >= 0 {
        // SAFETY: desfaz a chamada acima, que deu certo nesta mesma thread.
        unsafe { CoUninitialize() };
    }
    done?;
    if request.hProcess.is_null() {
        return Err(io::ErrorKind::NotFound.into());
    }
    // SAFETY: a opção `SEE_MASK_NOCLOSEPROCESS` entrega o processo a quem
    // chama, que deve fechá-lo.
    Ok(unsafe { OwnedHandle::from_raw_handle(request.hProcess) })
}

/// Começa uma operação e espera o fim dela, enquanto `wait` permitir. Devolve
/// quantos bytes passaram.
///
/// `start` recebe o estado que o Windows preenche. Ele e o que mais `start`
/// usar ficam livres quando esta função volta, mesmo se ela desistir.
fn overlapped(
    file: &File,
    offset: u64,
    wait: &mut dyn FnMut() -> bool,
    start: impl FnOnce(HANDLE, *mut OVERLAPPED) -> i32,
) -> io::Result<usize> {
    if !wait() {
        return Err(io::ErrorKind::TimedOut.into());
    }
    // SAFETY: todos os argumentos são opcionais.
    let event = unsafe { CreateEventW(ptr::null(), 1, 0, ptr::null()) };
    if event.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: o aviso acabou de ser criado, e só esta função o conhece.
    let event = unsafe { OwnedHandle::from_raw_handle(event) };
    let mut state = OVERLAPPED {
        hEvent: event.as_raw_handle(),
        ..OVERLAPPED::default()
    };
    state.Anonymous.Anonymous.Offset = offset as u32;
    state.Anonymous.Anonymous.OffsetHigh = (offset >> 32) as u32;
    let (file, state) = (file.as_raw_handle(), &raw mut state);
    if start(file, state) == 0 {
        let error = io::Error::last_os_error();
        // Qualquer outro erro diz que a operação nem começou.
        if error.raw_os_error() != Some(ERROR_IO_PENDING as i32) {
            return Err(error);
        }
    }
    let mut count = 0;
    let mut given_up = false;
    loop {
        let limit = if given_up { INFINITE } else { CHECK };
        // SAFETY: é a operação pedida acima, e `state` continua valendo.
        let done = unsafe { GetOverlappedResultEx(file, state, &raw mut count, limit, 0) };
        if done != 0 {
            return Ok(count as usize);
        }
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(WAIT_TIMEOUT as i32) {
            return Err(if given_up {
                io::ErrorKind::TimedOut.into()
            } else {
                error
            });
        }
        if !wait() {
            given_up = true;
            // SAFETY: é a mesma operação. O Windows ainda usa `state` até ela
            // acabar, então a próxima volta espera sem limite.
            unsafe { CancelIoEx(file, state) };
        }
    }
}

/// Tamanho para o Windows. Quem chama repete se sobrar algo.
fn short_len(bytes: &[u8]) -> u32 {
    u32::try_from(bytes.len()).unwrap_or(u32::MAX)
}

/// Número de uma pasta ou de um arquivo aberto no volume dele. No NTFS, é o
/// registro e a contagem de reaproveitamentos. Vem com o número do volume.
pub(super) fn file_id(file: &File) -> io::Result<(u64, u128)> {
    let mut found = FILE_ID_INFO::default();
    // SAFETY: é a estrutura que esta classe preenche.
    unsafe { info(file, FileIdInfo, &mut found) }?;
    let id = u128::from_le_bytes(found.FileId.Identifier);
    Ok((found.VolumeSerialNumber, id))
}

/// # Safety
///
/// `T` precisa ser o que `class` preenche, ou aceitar quaisquer bytes.
unsafe fn info<T>(file: &File, class: FILE_INFO_BY_HANDLE_CLASS, output: &mut T) -> io::Result<()> {
    // SAFETY: o arquivo está aberto, e o Windows só escreve dentro do tamanho
    // informado, que é o de `output`. Quem chama garante o tipo.
    let done = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            class,
            ptr::from_mut(output).cast(),
            size_of::<T>() as u32,
        )
    };
    check(done)
}

/// Sistema de arquivos do volume em que o arquivo aberto está.
pub(super) fn file_system_of(file: &File) -> io::Result<OsString> {
    let mut name = [0; NAME];
    // SAFETY: o arquivo está aberto, `name` tem o tamanho informado, e os
    // ponteiros nulos dizem que os outros dados não interessam.
    let done = unsafe {
        GetVolumeInformationByHandleW(
            file.as_raw_handle(),
            ptr::null_mut(),
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            name.as_mut_ptr(),
            NAME as u32,
        )
    };
    check(done)?;
    Ok(until_zero(&name))
}

/// Nome e sistema de arquivos do volume que começa em `root`, como `C:\`.
pub(super) fn volume_names(root: &OsStr) -> io::Result<(OsString, OsString, u32)> {
    let (root, mut label, mut system) = (wide(root), [0; NAME], [0; NAME]);
    let mut serial = 0;
    // SAFETY: `root` termina em zero, os dois textos têm o tamanho informado, o
    // número é uma variável local, e os ponteiros nulos dizem que os outros
    // dados não interessam.
    let done = unsafe {
        GetVolumeInformationW(
            root.as_ptr(),
            label.as_mut_ptr(),
            NAME as u32,
            &raw mut serial,
            ptr::null_mut(),
            ptr::null_mut(),
            system.as_mut_ptr(),
            NAME as u32,
        )
    };
    check(done)?;
    Ok((until_zero(&label), until_zero(&system), serial))
}

/// Espaço total e espaço livre do volume que começa em `root`.
pub(super) fn space(root: &OsStr) -> io::Result<(u64, u64)> {
    let (root, mut total, mut free) = (wide(root), 0, 0);
    // SAFETY: `root` termina em zero, e os ponteiros são de variáveis locais.
    let done = unsafe {
        GetDiskFreeSpaceExW(
            root.as_ptr(),
            ptr::null_mut(),
            &raw mut total,
            &raw mut free,
        )
    };
    check(done)?;
    Ok((total, free))
}

/// Letras em uso. O bit zero é o `A:`.
pub(super) fn drives() -> io::Result<u32> {
    // SAFETY: a função não recebe nada.
    match unsafe { GetLogicalDrives() } {
        0 => Err(io::Error::last_os_error()),
        letters => Ok(letters),
    }
}

/// Um dos valores `DRIVE_*` do Windows.
pub(super) fn drive_type(root: &OsStr) -> u32 {
    let root = wide(root);
    // SAFETY: `root` termina em zero.
    unsafe { GetDriveTypeW(root.as_ptr()) }
}

/// Indica se o disco perde tempo para mudar de posição, como todo HD.
pub(super) fn has_seek_penalty(volume: &File) -> io::Result<bool> {
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceSeekPenaltyProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let mut found = DEVICE_SEEK_PENALTY_DESCRIPTOR::default();
    let mut written = 0;
    // SAFETY: o volume está aberto, as duas estruturas são as desta consulta,
    // com o tamanho delas, e a chamada termina antes de a função voltar.
    let done = unsafe {
        DeviceIoControl(
            volume.as_raw_handle(),
            IOCTL_STORAGE_QUERY_PROPERTY,
            ptr::from_ref(&query).cast::<c_void>(),
            size_of_val(&query) as u32,
            ptr::from_mut(&mut found).cast::<c_void>(),
            size_of_val(&found) as u32,
            &raw mut written,
            ptr::null_mut(),
        )
    };
    check(done)?;
    Ok(found.IncursSeekPenalty)
}

fn check(done: i32) -> io::Result<()> {
    if done == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Texto com o zero final. Um zero no meio encurtaria o caminho, mas o Windows
/// não aceita zero em nomes.
fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

fn until_zero(text: &[u16]) -> OsString {
    let end = text.iter().position(|&unit| unit == 0);
    OsString::from_wide(&text[..end.unwrap_or(text.len())])
}
