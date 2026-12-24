//! Erros da interpretação.

use thiserror::Error;

/// Motivo pelo qual os bytes não puderam ser interpretados.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum NtfsError {
    /// O primeiro setor não é de um volume NTFS.
    #[error("o volume não é NTFS")]
    NotNtfs,
    /// Um campo do primeiro setor tem um valor impossível.
    #[error("primeiro setor do volume inválido: {0}")]
    Boot(&'static str),
    /// O registro não começa com a marca `FILE`.
    #[error("registro sem a marca do NTFS")]
    Signature,
    /// As marcas de fim de setor não combinam: a gravação foi interrompida ou
    /// o registro está estragado.
    #[error("registro gravado pela metade")]
    TornRecord,
    /// O cabeçalho do registro aponta para fora dele.
    #[error("cabeçalho de registro inválido")]
    Header,
    /// Um atributo não cabe no registro ou tem um campo impossível.
    #[error("atributo inválido")]
    Attribute,
    /// Uma lista de trechos está estragada.
    #[error("lista de trechos inválida")]
    Runs,
}
