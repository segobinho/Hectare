use crate::{Guard, Plan, Progress, Reason, delete::delete, trash};
use hectare_core::ItemPath;

/// Para onde os itens vão.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Method {
    /// Para a Lixeira do sistema. Dá para restaurar.
    Trash,
    /// Para lugar nenhum. Não dá para restaurar.
    Delete,
}

/// O que aconteceu com um item da lista.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// Endereço do item na árvore.
    pub item: ItemPath,
    /// O que saiu: o próprio item ou, se uma parte dele ficou, os itens de
    /// dentro. O conteúdo de uma pasta que saiu não aparece.
    pub gone: Vec<ItemPath>,
    /// Por que algo ficou.
    pub reason: Option<Reason>,
    /// Quantos itens de dentro ficaram. As pastas acima deles não contam.
    pub kept: u64,
}

impl Outcome {
    /// Indica se o item saiu inteiro.
    #[must_use]
    pub fn is_gone(&self) -> bool {
        self.gone.first() == Some(&self.item)
    }

    pub(crate) fn gone(item: ItemPath) -> Self {
        Self {
            gone: vec![item.clone()],
            item,
            reason: None,
            kept: 0,
        }
    }

    pub(crate) fn left(item: ItemPath, reason: Reason) -> Self {
        Self {
            // O que já não existe também sai da árvore.
            gone: match reason {
                Reason::Missing => vec![item.clone()],
                _ => Vec::new(),
            },
            item,
            reason: Some(reason),
            kept: 1,
        }
    }
}

/// Executa um plano confirmado. Cada item é conferido de novo antes de sair.
///
/// Devolve um resultado para cada item pedido, primeiro os que já tinham sido
/// recusados.
#[must_use]
pub fn run(plan: Plan, method: Method, guard: &Guard, progress: &Progress) -> Vec<Outcome> {
    let refused = plan.refused.into_iter();
    let mut outcomes: Vec<_> = refused
        .map(|(item, reason)| Outcome::left(item, reason))
        .collect();
    match method {
        Method::Trash => outcomes.extend(trash::move_all(&plan.items, guard, progress)),
        Method::Delete => {
            for (index, planned) in plan.items.iter().enumerate() {
                progress.begin(index);
                outcomes.push(if progress.is_stopped() {
                    Outcome::left(planned.item.clone(), Reason::Stopped)
                } else {
                    delete(planned, guard, progress)
                });
            }
        }
    }
    outcomes
}
