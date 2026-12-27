//! Problemas que não interrompem a varredura.

use hectare_core::{Completeness, EntryKind, Tree};
use std::{
    io,
    path::{MAIN_SEPARATOR, PathBuf},
};

#[cfg(test)]
mod tests;

/// Quantos problemas são guardados com detalhes.
const MAX_DETAILS: usize = 10_000;

/// Um item que não pôde ser lido.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    /// Onde aconteceu.
    pub path: PathBuf,
    /// O que estava sendo feito.
    pub operation: Operation,
    /// Tipo do problema.
    pub kind: IssueKind,
    /// Código do sistema, quando existe.
    pub code: Option<i32>,
}

/// O que a varredura estava fazendo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Operation {
    /// Listar o conteúdo de uma pasta.
    ListDir,
    /// Ler os dados de um item.
    ReadItem,
    /// Interpretar um registro da tabela de arquivos do NTFS.
    ReadRecord,
}

/// Tipo de um problema.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IssueKind {
    /// O sistema negou o acesso.
    Denied,
    /// Qualquer outra falha.
    Failed,
    /// Uma leitura salva, que não guarda o motivo.
    Unrecorded,
}

/// Todos os problemas de uma varredura.
#[derive(Clone, Debug, Default)]
pub struct Issues {
    details: Vec<Issue>,
    denied: u64,
    failed: u64,
    vanished: u64,
    unrecorded: u64,
}

impl Issues {
    /// As pastas que ficaram pela metade em uma leitura salva. O arquivo diz
    /// quais são, mas não por quê.
    #[must_use]
    pub fn of_saved(tree: &Tree) -> Self {
        let mut issues = Self::default();
        let mut pending = vec![tree.root().id()];
        while let Some(folder) = pending.pop() {
            let Some(entry) = tree.get(folder) else {
                continue;
            };
            if entry.completeness() == Completeness::Partial {
                issues.unrecorded += 1;
                if issues.details.len() < MAX_DETAILS {
                    let separator = MAIN_SEPARATOR as u8;
                    let path = tree.path(folder, separator).unwrap_or_default();
                    issues.details.push(Issue {
                        path: String::from_utf8_lossy(&path).into_owned().into(),
                        operation: Operation::ListDir,
                        kind: IssueKind::Unrecorded,
                        code: None,
                    });
                }
            }
            let folders = tree.children(folder).filter(|entry| {
                entry.kind() == EntryKind::Dir && entry.completeness() != Completeness::Complete
            });
            pending.extend(folders.map(|entry| entry.id()));
        }
        issues.details.sort_by(|a, b| a.path.cmp(&b.path));
        issues
    }

    /// Os primeiros 10 mil problemas. Os seguintes só entram na contagem.
    #[must_use]
    pub fn details(&self) -> &[Issue] {
        &self.details
    }

    /// Quantas vezes o sistema negou o acesso.
    #[must_use]
    pub const fn denied(&self) -> u64 {
        self.denied
    }

    /// Quantas outras falhas ocorreram.
    #[must_use]
    pub const fn failed(&self) -> u64 {
        self.failed
    }

    /// Quantos itens sumiram durante a varredura. É esperado em um disco em
    /// uso, e por isso não conta como problema.
    #[must_use]
    pub const fn vanished(&self) -> u64 {
        self.vanished
    }

    /// Total de problemas.
    #[must_use]
    pub const fn total(&self) -> u64 {
        self.denied + self.failed + self.unrecorded
    }

    /// Registra uma falha. Devolve `false` se o item apenas sumiu.
    pub(crate) fn add(
        &mut self,
        path: impl FnOnce() -> PathBuf,
        operation: Operation,
        error: &io::Error,
    ) -> bool {
        let kind = match error.kind() {
            io::ErrorKind::NotFound => {
                self.vanished += 1;
                return false;
            }
            io::ErrorKind::PermissionDenied => {
                self.denied += 1;
                IssueKind::Denied
            }
            _ => {
                self.failed += 1;
                IssueKind::Failed
            }
        };
        if self.details.len() < MAX_DETAILS {
            self.details.push(Issue {
                path: path(),
                operation,
                kind,
                code: error.raw_os_error(),
            });
        }
        true
    }
}
