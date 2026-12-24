//! Árvore de referência: simples, lenta e escrita de outro jeito.
//!
//! Serve de segunda opinião. Por isso não usa nada do `hectare-core` nem
//! repete as técnicas dele: cada item percorre todas as pastas acima e soma em
//! 128 bits.

use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

/// Caminho de um item, um nome por nível. A raiz é o caminho vazio.
pub type Path = Vec<Vec<u8>>;

/// Quanto de uma pasta chegou a ser lido.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    /// Tudo.
    Full,
    /// Uma parte.
    Partial,
    /// Nada: a pasta aparece na lista, e o conteúdo dela não.
    Never,
}

/// Um item que não é pasta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leaf {
    /// Tipo do item.
    pub kind: LeafKind,
    /// Espaço no disco.
    pub disk: u64,
    /// Tamanho do conteúdo.
    pub logical: u64,
    /// Segundos desde 1970, com zero para "sem data".
    pub modified: u32,
    /// Identidade, quando o arquivo tem mais de um nome.
    pub key: Option<u128>,
}

/// Tipo de um item que não é pasta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeafKind {
    /// Arquivo comum.
    File,
    /// Link simbólico ou junção.
    Link,
    /// Item especial, sem tamanho.
    Other,
}

/// Conteúdo de um item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content {
    /// Uma pasta.
    Dir(Reading),
    /// Qualquer outro item.
    Leaf(Leaf),
}

/// Um item da árvore de referência.
#[derive(Clone, Debug)]
pub struct Node {
    /// Posição da pasta-mãe, sempre menor que a deste item. Na raiz, zero.
    pub parent: usize,
    /// Nome, único dentro da pasta.
    pub name: Vec<u8>,
    /// O que o item é.
    pub content: Content,
    removed: bool,
}

impl Node {
    /// Cria um item.
    #[must_use]
    pub fn new(parent: usize, name: Vec<u8>, content: Content) -> Self {
        Self {
            parent,
            name,
            content,
            removed: false,
        }
    }
}

/// O que se espera de um item depois da soma.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    /// Espaço no disco contado neste item.
    pub disk: u128,
    /// Tamanho do conteúdo contado neste item.
    pub logical: u128,
    /// Itens que não são pastas, em qualquer nível abaixo.
    pub files: u32,
    /// Pastas, em qualquer nível abaixo.
    pub dirs: u32,
    /// Data mais recente.
    pub modified: u32,
    /// O tamanho foi contado em outro nome.
    pub shared: bool,
    /// Esta pasta não foi lida por completo.
    pub partial: bool,
    /// Alguma pasta abaixo não foi lida por completo.
    pub partial_below: bool,
}

/// Árvore de referência. O item zero é a raiz.
#[derive(Clone, Debug)]
pub struct Model {
    nodes: Vec<Node>,
}

impl Model {
    /// Cria uma árvore só com a raiz.
    #[must_use]
    pub fn new(root: Reading) -> Self {
        Self {
            nodes: vec![Node::new(0, Vec::new(), Content::Dir(root))],
        }
    }

    /// Acrescenta um item e devolve a posição dele.
    pub fn push(&mut self, node: Node) -> usize {
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    /// Muda quanto de uma pasta foi lido.
    pub fn set_reading(&mut self, index: usize, reading: Reading) {
        self.nodes[index].content = Content::Dir(reading);
    }

    /// Item de uma posição, ou `None` se ele saiu da árvore.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&Node> {
        self.nodes.get(index).filter(|node| !node.removed)
    }

    /// Posições dos itens que estão na árvore, com a raiz primeiro.
    pub fn live(&self) -> impl Iterator<Item = usize> {
        (0..self.nodes.len()).filter(|&index| !self.nodes[index].removed)
    }

    /// Posições dos filhos de uma pasta.
    pub fn children(&self, parent: usize) -> impl Iterator<Item = usize> {
        self.live()
            .filter(move |&index| index != 0 && self.nodes[index].parent == parent)
    }

    /// Tira um item e tudo que está dentro dele.
    pub fn remove(&mut self, index: usize) {
        self.clear(index);
        self.nodes[index].removed = true;
    }

    /// Troca o conteúdo de uma pasta pelo conteúdo da raiz de `new`.
    pub fn replace(&mut self, index: usize, new: &Self) {
        self.clear(index);
        self.nodes[index].content = new.nodes[0].content.clone();
        // Posição na árvore nova para posição nesta.
        let mut moved = BTreeMap::from([(0, index)]);
        for old in new.live().skip(1) {
            let mut node = new.nodes[old].clone();
            node.parent = moved[&node.parent];
            moved.insert(old, self.push(node));
        }
    }

    fn clear(&mut self, index: usize) {
        // A pasta-mãe vem antes, então uma passada alcança todos os níveis.
        let mut inside = vec![false; self.nodes.len()];
        inside[index] = true;
        for child in index + 1..self.nodes.len() {
            if inside[self.nodes[child].parent] {
                inside[child] = true;
                self.nodes[child].removed = true;
            }
        }
    }

    /// Caminho de um item.
    #[must_use]
    pub fn path(&self, mut index: usize) -> Path {
        let mut path = Vec::new();
        while index != 0 {
            path.push(self.nodes[index].name.clone());
            index = self.nodes[index].parent;
        }
        path.reverse();
        path
    }

    /// Calcula o resultado esperado de cada item, pelo caminho.
    #[must_use]
    pub fn totals(&self) -> BTreeMap<Path, Totals> {
        // Entre os nomes de um arquivo, o de menor caminho recebe o tamanho.
        let mut owners: BTreeMap<u128, Path> = BTreeMap::new();
        for index in self.live() {
            if let Some(key) = self.key(index) {
                let path = self.path(index);
                let owner = owners.entry(key).or_insert_with(|| path.clone());
                *owner = path.min(owner.clone());
            }
        }

        let mut totals: BTreeMap<Path, Totals> = self
            .live()
            .map(|index| (self.path(index), Totals::default()))
            .collect();
        for index in self.live() {
            let path = self.path(index);
            let shared = self.key(index).is_some_and(|key| owners[&key] != path);
            for level in 0..=path.len() {
                if let Some(total) = totals.get_mut(&path[..level]) {
                    self.count(index, shared, level == path.len(), total);
                }
            }
        }
        totals
    }

    /// Soma um item em si mesmo ou em uma das pastas acima dele.
    fn count(&self, index: usize, shared: bool, itself: bool, total: &mut Totals) {
        match &self.nodes[index].content {
            Content::Dir(reading) => {
                let partial = *reading != Reading::Full;
                if itself {
                    total.partial = partial;
                } else {
                    total.dirs += 1;
                    total.partial_below |= partial;
                }
            }
            Content::Leaf(leaf) => {
                if itself {
                    total.shared = shared;
                } else {
                    total.files += 1;
                }
                if !shared {
                    total.disk += u128::from(leaf.disk);
                    total.logical += u128::from(leaf.logical);
                }
                total.modified = total.modified.max(leaf.modified);
            }
        }
    }

    fn key(&self, index: usize) -> Option<u128> {
        match &self.nodes[index].content {
            Content::Leaf(leaf) => leaf.key,
            Content::Dir(_) => None,
        }
    }
}
