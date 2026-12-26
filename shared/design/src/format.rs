//! Números, tamanhos e datas no formato de cada idioma.

use hectare_core::{ByteSize, Timestamp};
use jiff::{civil::Date, tz::TimeZone};

#[cfg(test)]
mod tests;
use serde::{Deserialize, Serialize};

/// Idioma das telas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Language {
    /// Português do Brasil.
    #[serde(rename = "pt-BR")]
    Portuguese,
    /// Inglês.
    #[serde(rename = "en")]
    English,
}

impl Language {
    /// Os idiomas, na ordem em que aparecem na tela.
    pub const ALL: [Self; 2] = [Self::Portuguese, Self::English];

    /// Código usado nos arquivos de texto e nas preferências.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Portuguese => "pt-BR",
            Self::English => "en",
        }
    }

    /// Nome do idioma, escrito nele mesmo.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Portuguese => "Português",
            Self::English => "English",
        }
    }

    /// Lê um código. Devolve `None` para um idioma que não existe aqui.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|language| language.code() == code)
    }

    /// Idioma do sistema, ou inglês se ele não for português.
    #[must_use]
    pub fn from_system() -> Self {
        match sys_locale::get_locale() {
            Some(locale) if locale.starts_with("pt") => Self::Portuguese,
            _ => Self::English,
        }
    }

    const fn decimal(self) -> char {
        match self {
            Self::Portuguese => ',',
            Self::English => '.',
        }
    }

    const fn thousands(self) -> char {
        match self {
            Self::Portuguese => '.',
            Self::English => ',',
        }
    }

    /// Número inteiro, com separador de milhar.
    #[must_use]
    pub fn count(self, value: u64) -> String {
        let digits = value.to_string();
        let mut text = String::with_capacity(digits.len() + digits.len() / 3);
        for (index, digit) in digits.char_indices() {
            if index > 0 && (digits.len() - index).is_multiple_of(3) {
                text.push(self.thousands());
            }
            text.push(digit);
        }
        text
    }

    /// Tamanho com uma casa decimal, como `1,5 GB`.
    #[must_use]
    pub fn size(self, size: ByteSize) -> String {
        let size = size.to_human();
        let (whole, unit) = (self.count(size.whole()), size.unit());
        match unit {
            hectare_core::Unit::Bytes => format!("{whole} {}", unit.symbol()),
            _ => format!(
                "{whole}{}{} {}",
                self.decimal(),
                size.tenth(),
                unit.symbol()
            ),
        }
    }

    /// Quanto `part` é de `total`, em porcentagem com uma casa. Não inclui o
    /// sinal, que fica no título da coluna.
    #[must_use]
    pub fn percent(self, part: ByteSize, total: ByteSize) -> String {
        let (part, total) = (u128::from(part.bytes()), u128::from(total.bytes()));
        // Em inteiros, com arredondamento para o mais próximo.
        let tenths = (part * 1000 + total / 2).checked_div(total).unwrap_or(0);
        format!("{}{}{}", tenths / 10, self.decimal(), tenths % 10)
    }

    /// Dia, mês e ano, no fuso do computador.
    #[must_use]
    pub fn date(self, time: Timestamp) -> String {
        local_date(time, &TimeZone::system()).map_or_else(String::new, |date| self.day(date))
    }

    fn day(self, date: Date) -> String {
        let (day, month, year) = (date.day(), date.month(), date.year());
        match self {
            Self::Portuguese => format!("{day:02}/{month:02}/{year}"),
            Self::English => format!("{month:02}/{day:02}/{year}"),
        }
    }
}

fn local_date(time: Timestamp, zone: &TimeZone) -> Option<Date> {
    let time = jiff::Timestamp::from_second(time.unix()).ok()?;
    Some(zone.to_datetime(time).date())
}
