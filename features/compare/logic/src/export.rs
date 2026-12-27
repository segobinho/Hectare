//! Grava uma lista de diferenças, para planilha ou para outro programa.

use crate::diff::{Change, Comparison, Row};
use hectare_core::write_csv_cell;
use serde_json::json;
use std::io::{self, Write};

#[cfg(test)]
mod tests;

/// Versão do formato JSON. Muda quando um campo sai ou muda de sentido.
const JSON_FORMAT: u32 = 1;

/// O que uma planilha precisa saber sobre o idioma.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    /// Entre uma coluna e outra. Onde a vírgula separa os decimais, a planilha
    /// espera ponto e vírgula.
    pub separator: char,
    /// Títulos de nome, pasta, mudança, bytes antes, bytes agora e diferença.
    pub titles: [String; 6],
    /// Novo, cresceu, diminuiu, sumiu, igual e "não dá para comparar".
    pub changes: [String; 6],
}

/// Itens comparados a gravar.
#[derive(Clone, Copy, Debug)]
pub struct Export<'a> {
    /// Comparação a que os itens pertencem.
    pub comparison: &'a Comparison,
    /// Itens, na ordem em que vão aparecer.
    pub rows: &'a [Row],
}

impl Export<'_> {
    /// Escreve um CSV que abre direto em uma planilha.
    ///
    /// # Errors
    ///
    /// Os da escrita em `output`.
    pub fn write_csv(&self, output: &mut dyn Write, table: &Table) -> io::Result<()> {
        // Sem esta marca, o Excel troca as letras acentuadas.
        output.write_all("\u{FEFF}".as_bytes())?;
        let line = |output: &mut dyn Write, texts: [&str; 3], numbers: [&str; 3]| {
            for (index, text) in texts.into_iter().enumerate() {
                if index > 0 {
                    write!(output, "{}", table.separator)?;
                }
                write_csv_cell(output, text, table.separator)?;
            }
            // Um número negativo não é fórmula, e fica como número.
            for number in numbers {
                write!(output, "{}{number}", table.separator)?;
            }
            output.write_all(b"\r\n")
        };
        let [name, folder, change, before, after, difference] =
            table.titles.each_ref().map(String::as_str);
        line(output, [name, folder, change], [before, after, difference])?;
        self.each(|row, name, folder| {
            let change = &table.changes[row.change as usize];
            let before = self.comparison.size_before(row.item).bytes().to_string();
            let after = self.comparison.size_after(row.item).bytes().to_string();
            let is_known = row.change != Change::Unknown;
            let difference = is_known.then(|| row.difference.to_string());
            let numbers = [&before, &after, difference.as_deref().unwrap_or("")];
            let name = String::from_utf8_lossy(name);
            line(output, [&name, folder, change], numbers)
        })
    }

    /// Escreve um JSON para outro programa ler. O formato está descrito no
    /// README da fatia.
    ///
    /// # Errors
    ///
    /// Os da escrita em `output`.
    pub fn write_json(&self, output: &mut dyn Write) -> io::Result<()> {
        write!(output, "{{\"format\":{JSON_FORMAT},\"items\":[")?;
        let mut is_first = true;
        self.each(|row, name, folder| {
            let is_known = row.change != Change::Unknown;
            let mut item = json!({
                "name": String::from_utf8_lossy(name),
                "folder": folder,
                "change": change_name(row.change),
                "before_bytes": self.comparison.size_before(row.item).bytes(),
                "after_bytes": self.comparison.size_after(row.item).bytes(),
                "difference_bytes": is_known.then_some(row.difference),
            });
            if str::from_utf8(name).is_err() {
                item["name_bytes"] = name.into();
            }
            output.write_all(if is_first { b"\n" } else { b",\n" })?;
            is_first = false;
            Ok(serde_json::to_writer(&mut *output, &item)?)
        })?;
        output.write_all(b"\n]}\n")
    }

    /// Chama `write` com cada item, o nome e a pasta dele.
    fn each(&self, mut write: impl FnMut(&Row, &[u8], &str) -> io::Result<()>) -> io::Result<()> {
        let separator = separator(self.comparison.after().root().name());
        // Vizinhos na lista podem ser da mesma pasta.
        let mut last = None;
        for row in self.rows {
            let Some(entry) = self.comparison.entry(row.item) else {
                continue;
            };
            let is_new = row.item.after.is_some();
            let tree = if is_new {
                self.comparison.after()
            } else {
                self.comparison.before()
            };
            let parent = (is_new, entry.parent());
            if last.as_ref().is_none_or(|(id, _)| *id != parent) {
                let path = parent.1.and_then(|id| tree.path(id, separator));
                let path = String::from_utf8_lossy(&path.unwrap_or_default()).into_owned();
                last = Some((parent, path));
            }
            if let Some((_, folder)) = &last {
                write(row, entry.name(), folder)?;
            }
        }
        Ok(())
    }
}

/// O separador de pastas do sistema de onde a leitura veio, que pode não ser
/// este.
fn separator(root: &[u8]) -> u8 {
    if crate::format::is_windows_path(root) {
        b'\\'
    } else {
        b'/'
    }
}

/// Nome de uma mudança para outro programa ler.
pub(crate) const fn change_name(change: Change) -> &'static str {
    match change {
        Change::New => "new",
        Change::Grew => "grew",
        Change::Shrank => "shrank",
        Change::Gone => "gone",
        Change::Same => "same",
        Change::Unknown => "unknown",
    }
}
