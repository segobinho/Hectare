//! Listas de trechos: em que partes do disco um conteúdo está.

use crate::NtfsError;

#[cfg(test)]
mod tests;

/// Clusters seguidos de um conteúdo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    /// Primeiro cluster no volume. `None` em um buraco, que não ocupa disco.
    pub start: Option<u64>,
    /// Quantidade de clusters.
    pub clusters: u64,
}

/// Percorre uma lista de trechos. Termina depois do primeiro erro.
///
/// Cada trecho começa com um byte que diz quantos bytes têm o comprimento e a
/// posição. A posição é a distância até o trecho anterior.
pub fn runs(bytes: &[u8]) -> impl Iterator<Item = Result<Run, NtfsError>> {
    let mut rest = Some(bytes);
    let mut position = 0;
    std::iter::from_fn(move || {
        let (&header, bytes) = match rest.take().map(<[u8]>::split_first)? {
            Some((0, _)) => return None,
            Some(split) => split,
            None => return Some(Err(NtfsError::Runs)),
        };
        let Some((run, next)) = split_run(header, bytes, &mut position) else {
            return Some(Err(NtfsError::Runs));
        };
        rest = Some(next);
        Some(Ok(run))
    })
}

fn split_run<'a>(header: u8, bytes: &'a [u8], position: &mut i64) -> Option<(Run, &'a [u8])> {
    let (clusters, bytes) = bytes.split_at_checked(usize::from(header & 0xF))?;
    let (distance, bytes) = bytes.split_at_checked(usize::from(header >> 4))?;
    let clusters = signed(clusters)?;
    let start = if distance.is_empty() {
        None
    } else {
        *position = position.checked_add(signed(distance)?)?;
        // O fim do trecho também precisa caber.
        position.checked_add(clusters)?;
        Some(u64::try_from(*position).ok()?)
    };
    let clusters = u64::try_from(clusters).ok().filter(|&count| count > 0)?;
    Some((Run { start, clusters }, bytes))
}

/// Número com sinal, de 1 a 8 bytes.
fn signed(bytes: &[u8]) -> Option<i64> {
    let (last, _) = bytes.split_last()?;
    let mut full = [if last & 0x80 == 0 { 0 } else { 0xFF }; 8];
    full.get_mut(..bytes.len())?.copy_from_slice(bytes);
    Some(i64::from_le_bytes(full))
}
