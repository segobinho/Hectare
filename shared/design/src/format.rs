//! Números, tamanhos e datas no formato de cada idioma.

use hectare_core::{Age, ByteSize, FileKind, Timestamp};
use jiff::{
    civil::{Date, DateTime},
    tz::TimeZone,
};
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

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

    /// Entre as colunas de um arquivo de planilha. Onde a vírgula separa os
    /// decimais, a planilha espera ponto e vírgula.
    #[must_use]
    pub const fn column_separator(self) -> char {
        match self {
            Self::Portuguese => ';',
            Self::English => ',',
        }
    }

    /// Nome de um tipo de arquivo.
    #[must_use]
    pub const fn kind(self, kind: FileKind) -> &'static str {
        let [portuguese, english] = match kind {
            FileKind::Video => ["Vídeos", "Videos"],
            FileKind::Image => ["Imagens", "Images"],
            FileKind::Audio => ["Áudio", "Audio"],
            FileKind::Document => ["Documentos", "Documents"],
            FileKind::Archive => ["Compactados", "Archives"],
            FileKind::Program => ["Programas", "Programs"],
            FileKind::Code => ["Código", "Code"],
            FileKind::Other => ["Outros", "Other"],
        };
        match self {
            Self::Portuguese => portuguese,
            Self::English => english,
        }
    }

    /// Nome de uma faixa de idade.
    #[must_use]
    pub const fn age(self, age: Age) -> &'static str {
        let [portuguese, english] = match age {
            Age::Month => ["Este mês", "This month"],
            Age::HalfYear => ["Até 6 meses", "Up to 6 months"],
            Age::Year => ["6 meses a 1 ano", "6 months to 1 year"],
            Age::TwoYears => ["1 a 2 anos", "1 to 2 years"],
            Age::Older => ["Mais de 2 anos", "Over 2 years"],
        };
        match self {
            Self::Portuguese => portuguese,
            Self::English => english,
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

    /// Dia, mês por extenso e ano, como `1 dez. 2026`.
    #[must_use]
    pub fn long_date(self, time: Timestamp) -> String {
        let time = local(time, &TimeZone::system());
        time.map_or_else(String::new, |time| self.long_day(time.date()))
    }

    /// Como [`Self::long_date`], com a hora.
    #[must_use]
    pub fn date_and_time(self, time: Timestamp) -> String {
        let time = local(time, &TimeZone::system());
        time.map_or_else(String::new, |time| self.moment(time))
    }

    fn moment(self, time: DateTime) -> String {
        let (date, hour, minute) = (self.long_day(time.date()), time.hour(), time.minute());
        match self {
            Self::Portuguese => format!("{date}, {hour:02}:{minute:02}"),
            Self::English => {
                let half = if hour < 12 { "AM" } else { "PM" };
                let hour = (hour + 11) % 12 + 1;
                format!("{date}, {hour}:{minute:02} {half}")
            }
        }
    }

    fn long_day(self, date: Date) -> String {
        let month = usize::try_from(date.month() - 1).unwrap_or(0);
        let (day, year) = (date.day(), date.year());
        match self {
            // "Maio" já é curto e não é abreviado.
            Self::Portuguese => {
                let names = [
                    "jan.", "fev.", "mar.", "abr.", "maio", "jun.", "jul.", "ago.", "set.", "out.",
                    "nov.", "dez.",
                ];
                format!("{day} {} {year}", names[month % 12])
            }
            Self::English => {
                let names = [
                    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov",
                    "Dec",
                ];
                format!("{} {day}, {year}", names[month % 12])
            }
        }
    }

    /// Diferença de tamanho com o sinal, como `+1,5 GB` ou `−300,0 MB`.
    #[must_use]
    pub fn difference(self, bytes: i64) -> String {
        let size = self.size(ByteSize::new(bytes.unsigned_abs()));
        match bytes {
            0 => size,
            1.. => format!("+{size}"),
            // O sinal de menos tem a largura do sinal de mais. O hífen, não.
            _ => format!("\u{2212}{size}"),
        }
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
    local(time, zone).map(DateTime::date)
}

fn local(time: Timestamp, zone: &TimeZone) -> Option<DateTime> {
    let time = jiff::Timestamp::from_second(time.unix()).ok()?;
    Some(zone.to_datetime(time))
}
