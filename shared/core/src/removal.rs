//! O que muda quando itens são apagados do disco.

use crate::{ByteSize, ItemPath, NodeId, Tree, TreeError, hardlinks::HardLink};
use std::collections::{BTreeMap, HashMap, HashSet};

impl Tree {
    /// Quanto espaço fica livre ao apagar estes itens, com tudo que têm dentro.
    ///
    /// Um arquivo com outro nome fora deles não libera nada. Um item que está
    /// dentro de outro conta uma vez só.
    #[must_use]
    pub fn freed_by(&self, items: &[NodeId]) -> ByteSize {
        let items: HashSet<_> = items.iter().copied().collect();
        let is_inside = |id: Option<NodeId>| {
            let mut above = std::iter::successors(id, |&id| self.get(id)?.parent());
            above.any(|id| items.contains(&id))
        };
        let outermost = items.iter().filter_map(|&id| self.get(id));
        let total: u64 = outermost
            .filter(|entry| !is_inside(entry.parent()))
            .map(|entry| entry.disk().bytes())
            .sum();
        let links = &self.store().links;
        let stays = links.chunk_by(|a, b| a.key() == b.key()).map(|names| {
            // O tamanho está em um nome só. Se ele sai e outro fica, o espaço
            // continua ocupado.
            let mut entries = names.iter().filter_map(|link| self.get(link.node()));
            let counted = entries.find(|entry| !entry.is_shared());
            let counted = counted.filter(|entry| is_inside(Some(entry.id())));
            let is_kept = |link: &HardLink| !is_inside(Some(link.node()));
            let counted = counted.filter(|_| names.iter().any(is_kept));
            counted.map_or(0, |entry| entry.disk().bytes())
        });
        ByteSize::new(total.saturating_sub(stays.sum()))
    }

    /// Quantos nomes a leitura achou para cada um destes arquivos. Os que têm um
    /// só não aparecem.
    #[must_use]
    pub fn name_counts(&self, items: &[NodeId]) -> HashMap<NodeId, usize> {
        let items: HashSet<_> = items.iter().copied().collect();
        let names = self.store().links.chunk_by(|a, b| a.key() == b.key());
        names
            .flat_map(|names| names.iter().map(|link| (link.node(), names.len())))
            .filter(|(id, _)| items.contains(id))
            .collect()
    }

    /// Procura vários itens de uma vez. Lê cada pasta uma vez só.
    ///
    /// Os endereços que não existem ficam de fora do resultado.
    #[must_use]
    pub fn find_all(&self, items: &[ItemPath]) -> Vec<NodeId> {
        let mut folders = BTreeMap::<_, HashSet<&[u8]>>::new();
        let mut found = Vec::with_capacity(items.len());
        for item in items {
            match item.parent() {
                Some(folder) => {
                    folders.entry(folder).or_default().insert(item.name());
                }
                None => found.push(NodeId::ROOT),
            }
        }
        for (folder, names) in folders {
            let Some(folder) = self.find(&folder) else {
                continue;
            };
            let children = self.children(folder);
            found.extend(
                children
                    .filter(|child| names.contains(child.name()))
                    .map(|child| child.id()),
            );
        }
        found
    }

    /// Uma cópia sem estes itens, com os totais refeitos. Os que ficam mantêm
    /// a posição.
    ///
    /// # Errors
    ///
    /// Recusa a raiz.
    pub fn without(&self, items: &[ItemPath]) -> Result<Self, TreeError> {
        let mut tree = self.clone().edit();
        for id in self.find_all(items) {
            match tree.remove(id) {
                // Já saiu junto com a pasta em que estava.
                Ok(()) | Err(TreeError::UnknownItem) => {}
                Err(error) => return Err(error),
            }
        }
        tree.finish()
    }
}
