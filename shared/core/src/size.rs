//! Tamanhos em bytes.

use std::fmt;

#[cfg(test)]
mod tests;

/// Quantidade de bytes.
///
/// Existe para que um tamanho não seja confundido com outros números e para
/// que as somas nunca estourem em silêncio.
///
/// ```
/// use hectare_core::ByteSize;
///
/// assert_eq!(ByteSize::new(1_536).to_string(), "1.5 KB");
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ByteSize(u64);

impl ByteSize {
    /// Nenhum byte.
    pub const ZERO: Self = Self(0);

    /// Cria um tamanho a partir da quantidade de bytes.
    #[must_use]
    pub const fn new(bytes: u64) -> Self {
        Self(bytes)
    }

    /// Quantidade exata de bytes.
    #[must_use]
    pub const fn bytes(self) -> u64 {
        self.0
    }

    /// Soma dois tamanhos. Devolve `None` se o resultado não couber em 64 bits.
    #[must_use]
    pub const fn checked_add(self, other: Self) -> Option<Self> {
        match self.0.checked_add(other.0) {
            Some(bytes) => Some(Self(bytes)),
            None => None,
        }
    }

    /// Soma vários tamanhos. Devolve `None` se o resultado não couber em 64 bits.
    #[must_use]
    pub fn checked_sum(sizes: impl IntoIterator<Item = Self>) -> Option<Self> {
        sizes.into_iter().try_fold(Self::ZERO, Self::checked_add)
    }

    /// Escolhe a unidade mais legível e arredonda para uma casa decimal.
    ///
    /// O valor é arredondado para o mais próximo, e a metade sobe.
    #[must_use]
    pub fn to_human(self) -> HumanSize {
        if self.0 < Unit::STEP {
            return HumanSize {
                tenths: self.0 * 10,
                unit: Unit::Bytes,
            };
        }
        let mut size = HumanSize::in_unit(self.0, Unit::Kilobytes);
        for unit in Unit::ABOVE_KILOBYTES {
            // Compara o valor já arredondado, para nunca mostrar "1024.0 KB".
            if size.tenths < Unit::STEP * 10 {
                break;
            }
            size = HumanSize::in_unit(self.0, unit);
        }
        size
    }
}

impl fmt::Display for ByteSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.to_human().fmt(f)
    }
}

/// Tamanho arredondado para leitura.
///
/// As partes ficam separadas para que a interface use o separador decimal de
/// cada idioma. O texto padrão usa ponto.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HumanSize {
    tenths: u64,
    unit: Unit,
}

impl HumanSize {
    /// Arredonda `bytes` para décimos de `unit`, que precisa estar acima de bytes.
    fn in_unit(bytes: u64, unit: Unit) -> Self {
        let unit_bytes = unit.bytes();
        let (whole, rest) = (bytes / unit_bytes, bytes % unit_bytes);
        // Cabe em 64 bits: `unit_bytes` vai de 2^10 a 2^60, então `whole` é
        // menor que 2^54 e `rest` é menor que 2^60.
        let tenths = whole * 10 + (rest * 10 + unit_bytes / 2) / unit_bytes;
        Self { tenths, unit }
    }

    /// Parte inteira.
    #[must_use]
    pub const fn whole(self) -> u64 {
        self.tenths / 10
    }

    /// Casa decimal, de 0 a 9. É sempre 0 quando a unidade é [`Unit::Bytes`].
    #[must_use]
    pub const fn tenth(self) -> u64 {
        self.tenths % 10
    }

    /// Unidade escolhida.
    #[must_use]
    pub const fn unit(self) -> Unit {
        self.unit
    }
}

impl fmt::Display for HumanSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let symbol = self.unit.symbol();
        match self.unit {
            Unit::Bytes => write!(f, "{} {symbol}", self.whole()),
            _ => write!(f, "{}.{} {symbol}", self.whole(), self.tenth()),
        }
    }
}

/// Unidade de tamanho, em múltiplos de 1024, como no Windows Explorer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unit {
    /// Bytes.
    Bytes,
    /// 1024 bytes.
    Kilobytes,
    /// 1024 KB.
    Megabytes,
    /// 1024 MB.
    Gigabytes,
    /// 1024 GB.
    Terabytes,
    /// 1024 TB.
    Petabytes,
    /// 1024 PB. É a maior unidade necessária para 64 bits.
    Exabytes,
}

impl Unit {
    const STEP: u64 = 1024;

    const ABOVE_KILOBYTES: [Self; 5] = [
        Self::Megabytes,
        Self::Gigabytes,
        Self::Terabytes,
        Self::Petabytes,
        Self::Exabytes,
    ];

    /// Quantos bytes há em uma unidade.
    #[must_use]
    pub const fn bytes(self) -> u64 {
        Self::STEP.pow(self as u32)
    }

    /// Símbolo curto, como `KB`.
    #[must_use]
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Bytes => "B",
            Self::Kilobytes => "KB",
            Self::Megabytes => "MB",
            Self::Gigabytes => "GB",
            Self::Terabytes => "TB",
            Self::Petabytes => "PB",
            Self::Exabytes => "EB",
        }
    }
}
