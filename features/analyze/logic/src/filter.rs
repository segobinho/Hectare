//! O que procurar.

use crate::fold::Folder;
use hectare_core::{Age, ByteSize, Entry, EntryKind, FileKind, ItemPath, NodeId, Timestamp, Tree};

#[cfg(test)]
mod tests;

/// Tempo desde a última mudança.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AgeFilter {
    /// Só uma das faixas.
    Within(Age),
    /// Sem mudar há mais dias que isto.
    OlderThan(u32),
}

impl AgeFilter {
    /// Um item sem data nunca entra.
    fn accepts(self, now: Timestamp, modified: Option<Timestamp>) -> bool {
        const DAY: i64 = 24 * 60 * 60;
        modified.is_some_and(|modified| match self {
            Self::Within(age) => Age::at(now, modified) == age,
            Self::OlderThan(days) => now.unix() - modified.unix() > i64::from(days) * DAY,
        })
    }
}

/// Condições de uma busca. Um arquivo precisa atender a todas. Sem nenhuma,
/// todos os arquivos entram.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    /// Palavras que o nome precisa ter, em qualquer ordem. Maiúsculas e acentos
    /// não importam.
    pub name: String,
    /// Tipo de arquivo.
    pub kind: Option<FileKind>,
    /// Ocupa mais que isto no disco.
    pub larger_than: Option<ByteSize>,
    /// Tempo desde a última mudança.
    pub age: Option<AgeFilter>,
    /// Só dentro desta pasta. A raiz é o lugar inteiro.
    pub folder: ItemPath,
}

impl Filter {
    /// Indica se não há condição nenhuma.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        let Self {
            name,
            kind,
            larger_than,
            age,
            folder,
        } = self;
        name.trim().is_empty()
            && kind.is_none()
            && larger_than.is_none()
            && age.is_none()
            && folder.is_root()
    }
}

/// Um [`Filter`] pronto para uma árvore.
pub(crate) struct Matcher<'a> {
    tree: &'a Tree,
    words: Vec<String>,
    /// Resposta para cada extensão da árvore, se houver filtro de tipo.
    kinds: Option<Vec<bool>>,
    larger_than: Option<ByteSize>,
    age: Option<AgeFilter>,
    now: Timestamp,
    /// `None` é a árvore inteira.
    folder: Option<NodeId>,
}

/// O que uma thread guarda de um item para o outro.
#[derive(Default)]
pub(crate) struct Memo {
    folder: Folder,
    /// Última pasta conferida. Os arquivos de uma pasta ficam lado a lado.
    parent: Option<(NodeId, bool)>,
}

impl<'a> Matcher<'a> {
    /// Devolve `None` se a pasta do filtro não existe nesta árvore.
    pub(crate) fn new(tree: &'a Tree, filter: &Filter, now: Timestamp) -> Option<Self> {
        let folder = match &filter.folder {
            folder if folder.is_root() => None,
            folder => Some(tree.find(folder)?),
        };
        let name = Folder::default().fold(filter.name.as_bytes()).to_owned();
        let is_wanted = |wanted| {
            let kinds = tree.extensions().map(FileKind::of_extension);
            kinds.map(|kind| kind == wanted).collect()
        };
        Some(Self {
            tree,
            words: name.split_whitespace().map(str::to_owned).collect(),
            kinds: filter.kind.map(is_wanted),
            larger_than: filter.larger_than,
            age: filter.age,
            now,
            folder,
        })
    }

    /// O nome fica por último, porque é o que mais custa.
    pub(crate) fn accepts(&self, entry: &Entry<'_>, memo: &mut Memo) -> bool {
        entry.kind() == EntryKind::File
            && self
                .kinds
                .as_ref()
                .is_none_or(|kinds| kinds[entry.extension_id().index()])
            && self.larger_than.is_none_or(|size| entry.disk() > size)
            && self
                .age
                .is_none_or(|age| age.accepts(self.now, entry.modified()))
            && self.is_in_folder(entry, memo)
            && self.has_words(entry.name(), memo)
    }

    fn has_words(&self, name: &[u8], memo: &mut Memo) -> bool {
        if self.words.is_empty() {
            return true;
        }
        let name = memo.folder.fold(name);
        self.words.iter().all(|word| name.contains(word.as_str()))
    }

    fn is_in_folder(&self, entry: &Entry<'_>, memo: &mut Memo) -> bool {
        let Some(folder) = self.folder else {
            return true;
        };
        let Some(parent) = entry.parent() else {
            return false;
        };
        if let Some((known, answer)) = memo.parent
            && known == parent
        {
            return answer;
        }
        let mut current = Some(parent);
        while let Some(id) = current.filter(|&id| id != folder) {
            current = self.tree.get(id).and_then(|entry| entry.parent());
        }
        memo.parent = Some((parent, current.is_some()));
        current.is_some()
    }
}
