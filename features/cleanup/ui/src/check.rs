//! A conferência e a limpeza, fora da thread da tela.

use hectare_core::{ByteSize, ItemPath, Tree};
use hectare_ops::{Guard, Method, Outcome, Plan, Progress, Target, prepare, run};
use std::{collections::HashSet, path::PathBuf, sync::Arc};

/// O que se quer apagar.
pub(crate) struct Order {
    pub tree: Arc<Tree>,
    /// Lugar de onde a árvore foi lida.
    pub root: PathBuf,
    pub items: Vec<ItemPath>,
    /// Pastas do próprio Hectare.
    pub own: Vec<PathBuf>,
}

/// Um plano conferido, à espera da confirmação.
pub(crate) struct Checked {
    tree: Arc<Tree>,
    guard: Guard,
    pub plan: Plan,
    /// Espaço que o plano libera.
    pub size: ByteSize,
}

impl Order {
    /// Confere cada item no disco. Nada é apagado.
    ///
    /// Devolve `None` se não deu para saber quais lugares proteger.
    pub(crate) fn check(self, progress: &Progress) -> Option<Checked> {
        let guard = Guard::new(&self.own).ok()?;
        let ids = self.tree.find_all(&self.items);
        let targets = Target::all(&self.tree, &self.root, &ids);
        let plan = prepare(&targets, &guard, progress);
        let freeing = plan.items().iter().filter(|item| !item.has_other_names());
        let freeing: Vec<_> = freeing.map(|item| item.item().clone()).collect();
        let size = self.tree.freed_by(&self.tree.find_all(&freeing));
        Some(Checked {
            tree: self.tree,
            guard,
            plan,
            size,
        })
    }
}

/// O que aconteceu na limpeza.
pub(crate) struct Cleaned {
    pub old: Arc<Tree>,
    /// A árvore sem o que saiu. É `None` se nada saiu.
    pub new: Option<Arc<Tree>>,
    pub outcomes: Vec<Outcome>,
    /// Espaço que os itens ocupavam.
    pub freed: ByteSize,
}

impl Checked {
    /// Executa o plano que a pessoa confirmou.
    pub(crate) fn clean(self, method: Method, progress: &Progress) -> Cleaned {
        let items = self.plan.items().iter();
        let named_elsewhere: HashSet<_> = items
            .filter(|item| item.has_other_names())
            .map(|item| item.item().clone())
            .collect();
        let outcomes = run(self.plan, method, &self.guard, progress);
        let gone: Vec<_> = outcomes
            .iter()
            .flat_map(|outcome| outcome.gone.iter().cloned())
            .collect();
        let is_empty = gone.is_empty();
        // O disco já mudou. Se a árvore nova falhasse, a antiga continuaria.
        let new = (!is_empty)
            .then(|| self.tree.without(&gone).ok())
            .flatten()
            .map(Arc::new);
        let freed = new.as_ref().map_or(0, |new| {
            let still_used = gone.iter().filter(|item| named_elsewhere.contains(item));
            let still_used = still_used.filter_map(|item| self.tree.find(item));
            let still_used = still_used.filter_map(|id| self.tree.get(id));
            let still_used: u64 = still_used.map(|entry| entry.disk().bytes()).sum();
            let before = self.tree.root().disk().bytes();
            let after = new.root().disk().bytes();
            before.saturating_sub(after).saturating_sub(still_used)
        });
        Cleaned {
            old: self.tree,
            new,
            outcomes,
            freed: ByteSize::new(freed),
        }
    }
}
