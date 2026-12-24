//! As chamadas do Windows que a biblioteca padrão não oferece.
//!
//! Todo o `unsafe` do projeto fica neste arquivo, atrás de funções seguras.

#![allow(unsafe_code, reason = "o Windows só oferece estas funções assim")]

use std::{
    ffi::{OsStr, OsString, c_void},
    fs::File,
    io,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        io::AsRawHandle,
    },
    ptr,
};
use windows_sys::Win32::{
    Foundation::ERROR_NO_MORE_FILES,
    Storage::FileSystem::{
        FILE_INFO_BY_HANDLE_CLASS, FILE_STANDARD_INFO, FileIdExtdDirectoryInfo, FileStandardInfo,
        GetDiskFreeSpaceExW, GetDriveTypeW, GetFileInformationByHandleEx, GetLogicalDrives,
        GetVolumeInformationByHandleW, GetVolumeInformationW,
    },
    System::{
        IO::DeviceIoControl,
        Ioctl::{
            DEVICE_SEEK_PENALTY_DESCRIPTOR, IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery,
            STORAGE_PROPERTY_QUERY, StorageDeviceSeekPenaltyProperty,
        },
    },
};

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
pub(super) fn volume_names(root: &OsStr) -> io::Result<(OsString, OsString)> {
    let (root, mut label, mut system) = (wide(root), [0; NAME], [0; NAME]);
    // SAFETY: `root` termina em zero, os dois textos têm o tamanho informado,
    // e os ponteiros nulos dizem que os outros dados não interessam.
    let done = unsafe {
        GetVolumeInformationW(
            root.as_ptr(),
            label.as_mut_ptr(),
            NAME as u32,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            system.as_mut_ptr(),
            NAME as u32,
        )
    };
    check(done)?;
    Ok((until_zero(&label), until_zero(&system)))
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
