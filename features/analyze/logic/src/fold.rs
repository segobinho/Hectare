//! Texto sem diferença entre maiúsculas, minúsculas e acentos.

use icu_normalizer::DecomposingNormalizerBorrowed;

#[cfg(test)]
mod tests;

/// Prepara nomes para a comparação. Guarda o espaço usado de um para o outro.
#[derive(Default)]
pub(crate) struct Folder {
    text: String,
}

impl Folder {
    /// O nome em minúsculas e sem acentos.
    ///
    /// Um nome que não é texto válido troca a parte estranha pelo sinal de
    /// caractere desconhecido.
    pub(crate) fn fold(&mut self, name: &[u8]) -> &str {
        self.text.clear();
        match str::from_utf8(name) {
            // Quase todos os nomes. O caminho completo leva cinco vezes mais.
            Ok(text) if text.is_ascii() => {
                self.text.push_str(text);
                self.text.make_ascii_lowercase();
            }
            Ok(text) => self.fold_text(text),
            Err(_) => self.fold_text(&String::from_utf8_lossy(name)),
        }
        &self.text
    }

    fn fold_text(&mut self, text: &str) {
        // Cada letra acentuada vira a letra e o acento, que então sai.
        let split = DecomposingNormalizerBorrowed::new_nfd().normalize_iter(text.chars());
        let letters = split.filter(|&letter| !is_accent(letter));
        self.text
            .extend(letters.flat_map(char::to_lowercase).map(|letter| {
                // As duas formas do sigma grego valem o mesmo.
                if letter == 'ς' { 'σ' } else { letter }
            }));
    }
}

const fn is_accent(letter: char) -> bool {
    matches!(letter, '\u{300}'..='\u{36F}')
}
