//! Erros da árvore.

use thiserror::Error;

/// Motivo pelo qual a árvore recusou uma operação.
///
/// Fora de [`TreeBuilder::finish`](crate::TreeBuilder::finish), que consome a
/// construção, uma operação recusada não altera nada.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum TreeError {
    /// A árvore chegou ao limite de itens ou de pastas.
    #[error("a árvore passou do limite de itens")]
    TooManyItems,
    /// Os nomes, juntos, passaram do limite de 4 GiB.
    #[error("os nomes passaram do limite de memória")]
    TooManyNameBytes,
    /// Um nome sozinho passou do limite.
    #[error("nome longo demais: {0} bytes")]
    NameTooLong(usize),
    /// Todo item precisa de um nome.
    #[error("item sem nome")]
    EmptyName,
    /// O lote é de uma pasta que ainda não apareceu em nenhum outro lote, ou
    /// que já foi removida.
    #[error("lote de uma pasta desconhecida")]
    UnknownDir,
    /// O conteúdo da pasta já tinha chegado.
    #[error("a pasta já foi lida")]
    DirAlreadyRead,
    /// Uma pasta entregue em partes ainda não terminou, e o lote é de outra.
    #[error("outra pasta ainda está sendo recebida")]
    AnotherDirOpen,
    /// Duas pastas usam o mesmo número.
    #[error("número de pasta repetido")]
    DirIdReused,
    /// O item não existe ou já foi removido.
    #[error("item desconhecido")]
    UnknownItem,
    /// Só uma pasta pode ser relida.
    #[error("o item não é uma pasta")]
    NotADir,
    /// A raiz não pode ser removida.
    #[error("a raiz não pode ser removida")]
    RootRemoval,
    /// A soma dos tamanhos não cabe em 64 bits.
    #[error("a soma dos tamanhos não cabe em 64 bits")]
    SizeOverflow,
}
