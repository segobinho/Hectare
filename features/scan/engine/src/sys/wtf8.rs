//! Conversão entre os nomes do Windows, em UTF-16, e os bytes da árvore.
//!
//! O NTFS aceita metades soltas de pares do UTF-16. O WTF-8 as guarda como se
//! fossem caracteres comuns, e é o que a biblioteca padrão usa por dentro.

#[cfg(all(test, windows))]
mod tests;

/// Escreve um nome em `output`, no lugar do que havia.
pub(crate) fn encode(name: impl Iterator<Item = u16>, output: &mut Vec<u8>) {
    output.clear();
    for unit in char::decode_utf16(name) {
        match unit {
            Ok(letter) if letter.is_ascii() => output.push(letter as u8),
            Ok(letter) => output.extend_from_slice(letter.encode_utf8(&mut [0; 4]).as_bytes()),
            Err(half) => {
                let half = half.unpaired_surrogate();
                let tail = |bits: u16| 0x80 | (bits & 0x3F) as u8;
                output.extend([0xE0 | (half >> 12) as u8, tail(half >> 6), tail(half)]);
            }
        }
    }
}

/// Desfaz [`encode`]. Só aceita bytes que vieram dela ou da biblioteca padrão.
#[cfg(windows)]
pub(crate) fn decode(name: &[u8]) -> Vec<u16> {
    let mut units = Vec::with_capacity(name.len());
    for chunk in name.utf8_chunks() {
        units.extend(chunk.valid().encode_utf16());
        // Uma metade solta tem três bytes, que chegam em pedaços inválidos.
        for &byte in chunk.invalid() {
            match byte {
                0xE0.. => units.push(u16::from(byte & 0x0F)),
                _ => {
                    if let Some(half) = units.last_mut() {
                        *half = *half << 6 | u16::from(byte & 0x3F);
                    }
                }
            }
        }
    }
    units
}
