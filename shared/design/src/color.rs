//! Contas de cor, sem depender da interface.

use serde::{Deserialize, Deserializer, de::Error};
use std::{fmt, str::FromStr};

#[cfg(test)]
mod tests;

/// Cor cheia, em vermelho, verde e azul.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Color {
    red: u8,
    green: u8,
    blue: u8,
}

/// O texto não é uma cor no formato `#RRGGBB`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidColor;

impl Color {
    /// Preto do texto sobre cores claras. Não é puro, para cansar menos.
    pub const INK: Self = Self::new(0x11, 0x11, 0x11);
    /// Branco.
    pub const WHITE: Self = Self::new(0xFF, 0xFF, 0xFF);

    /// Junta os três componentes.
    #[must_use]
    pub const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    /// Os três componentes, de 0 a 1.
    #[must_use]
    pub fn channels(self) -> [f32; 3] {
        [self.red, self.green, self.blue].map(|channel| f32::from(channel) / 255.)
    }

    /// Põe `amount` de `other` nesta cor, de 0 (nada) a 1 (só a outra).
    #[must_use]
    pub fn mix(self, other: Self, amount: f32) -> Self {
        let blend = |from: u8, to: u8| {
            let (from, to) = (f32::from(from), f32::from(to));
            (from + (to - from) * amount).round().clamp(0., 255.) as u8
        };
        Self {
            red: blend(self.red, other.red),
            green: blend(self.green, other.green),
            blue: blend(self.blue, other.blue),
        }
    }

    /// Contraste entre duas cores, de 1 a 21, pela conta das normas de
    /// acessibilidade (WCAG 2).
    #[must_use]
    pub fn contrast(self, other: Self) -> f32 {
        let (one, two) = (self.luminance(), other.luminance());
        (one.max(two) + 0.05) / (one.min(two) + 0.05)
    }

    /// A cor de texto que mais se destaca sobre esta: preto ou branco.
    #[must_use]
    pub fn ink(self) -> Self {
        if self.contrast(Self::INK) >= self.contrast(Self::WHITE) {
            Self::INK
        } else {
            Self::WHITE
        }
    }

    fn luminance(self) -> f32 {
        let [red, green, blue] = self.channels().map(|channel| {
            if channel <= 0.040_45 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    }
}

impl FromStr for Color {
    type Err = InvalidColor;

    fn from_str(text: &str) -> Result<Self, InvalidColor> {
        let digits = text.strip_prefix('#').ok_or(InvalidColor)?;
        // O sinal seria aceito pela leitura do número.
        if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(InvalidColor);
        }
        let value = u32::from_str_radix(digits, 16).map_err(|_| InvalidColor)?;
        let [_, red, green, blue] = value.to_be_bytes();
        Ok(Self::new(red, green, blue))
    }
}

impl fmt::Debug for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02X}{:02X}{:02X}", self.red, self.green, self.blue)
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse()
            .map_err(|_| D::Error::custom(format!("invalid color `{text}`")))
    }
}
