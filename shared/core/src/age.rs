//! Há quanto tempo um item não muda.

use crate::Timestamp;

#[cfg(test)]
mod tests;

/// Faixa de tempo desde a última mudança.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Age {
    /// Até 30 dias, ou com data no futuro.
    Month,
    /// Até 182 dias.
    HalfYear,
    /// Até 365 dias.
    Year,
    /// Até 730 dias.
    TwoYears,
    /// Mais que isso.
    Older,
}

impl Age {
    /// Último dia de cada faixa. A última não tem fim.
    const LAST_DAYS: [i64; 4] = [30, 182, 365, 730];

    /// Todas as faixas, da mais recente para a mais antiga.
    pub const ALL: [Self; 5] = [
        Self::Month,
        Self::HalfYear,
        Self::Year,
        Self::TwoYears,
        Self::Older,
    ];

    /// Faixa de um item modificado em `modified`.
    #[must_use]
    pub fn at(now: Timestamp, modified: Timestamp) -> Self {
        let days = Self::LAST_DAYS.map(|days| days * 24 * 60 * 60);
        let seconds = now.unix() - modified.unix();
        Self::ALL[days.partition_point(|&last| last < seconds)]
    }
}
