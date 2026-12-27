//! Células de uma tabela em texto, para planilhas.

use std::io::{self, Write};

#[cfg(test)]
mod tests;

/// Escreve uma célula de CSV, com aspas quando ela precisa.
///
/// Um texto que a planilha leria como fórmula ganha um apóstrofo na frente: um
/// nome de arquivo não pode virar conta.
///
/// # Errors
///
/// Os da escrita em `output`.
pub fn write_csv_cell(output: &mut dyn Write, cell: &str, separator: char) -> io::Result<()> {
    let is_formula = cell.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let needs_quotes = cell.contains([separator, '"', '\n', '\r']);
    let guard = if is_formula { "'" } else { "" };
    if needs_quotes {
        write!(output, "\"{guard}{}\"", cell.replace('"', "\"\""))
    } else {
        write!(output, "{guard}{cell}")
    }
}
