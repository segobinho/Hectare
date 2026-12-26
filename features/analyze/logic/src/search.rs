//! Arquivos que atendem a um filtro, do maior para o menor.

use crate::{
    Cancel, Filter,
    filter::{Matcher, Memo},
    parallel::walk,
};
use hectare_core::{ByteSize, NodeId, Timestamp, Tree};
use std::cmp::Reverse;

#[cfg(test)]
mod tests;

/// Um arquivo encontrado.
///
/// Guarda só o necessário para a ordem. O nome e a pasta vêm da árvore, quando
/// a linha aparece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    /// Espaço que ocupa no disco.
    pub disk: ByteSize,
    /// O arquivo, na árvore pesquisada.
    pub id: NodeId,
}

// Cada resultado custa isto. Um milhão deles usa 16 MB.
const _: () = assert!(size_of::<Hit>() == 16);

/// Resultado de uma busca.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// Do maior para o menor. Tamanhos iguais seguem a ordem da leitura.
    pub hits: Vec<Hit>,
    /// Quanto os arquivos encontrados ocupam.
    pub total: ByteSize,
}

/// Procura em toda a árvore.
///
/// `now` é o momento a partir do qual as idades contam. Se a pasta do filtro
/// não existe mais, nada é encontrado. Devolve `None` se alguém cancelar.
#[must_use]
pub fn search(tree: &Tree, filter: &Filter, now: Timestamp, cancel: &Cancel) -> Option<Found> {
    collect(tree, filter, now, cancel, usize::MAX)
}

/// Os `limit` maiores arquivos da árvore. O total é só o deles.
///
/// Devolve `None` se alguém cancelar.
#[must_use]
pub fn largest(tree: &Tree, limit: usize, cancel: &Cancel) -> Option<Found> {
    // Sem filtro de idade, o momento não importa.
    collect(tree, &Filter::default(), Timestamp::LAST, cancel, limit)
}

fn collect(
    tree: &Tree,
    filter: &Filter,
    now: Timestamp,
    cancel: &Cancel,
    limit: usize,
) -> Option<Found> {
    let Some(matcher) = Matcher::new(tree, filter, now) else {
        return Some(Found::default());
    };
    let found = walk(tree, cancel, |(hits, memo): &mut (Vec<Hit>, Memo), part| {
        for entry in part {
            if matcher.accepts(&entry, memo) {
                hits.push(Hit {
                    disk: entry.disk(),
                    id: entry.id(),
                });
            }
        }
        // Só o que ainda pode entrar na lista final continua guardado.
        keep_largest(hits, limit);
    })?;
    let mut found = found.into_iter().map(|(hits, _)| hits);
    let mut hits = found.next().unwrap_or_default();
    // Cada lista sai da memória assim que é copiada.
    found.for_each(|more| hits.extend(more));
    keep_largest(&mut hits, limit);
    hits.sort_unstable_by_key(order);
    // A soma da árvore inteira já coube em 64 bits.
    let total = hits.iter().map(|hit| hit.disk.bytes()).sum();
    Some(Found {
        hits,
        total: ByteSize::new(total),
    })
}

fn order(hit: &Hit) -> (Reverse<ByteSize>, NodeId) {
    (Reverse(hit.disk), hit.id)
}

fn keep_largest(hits: &mut Vec<Hit>, limit: usize) {
    if hits.len() > limit {
        hits.select_nth_unstable_by_key(limit, order);
        hits.truncate(limit);
    }
}
