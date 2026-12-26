//! Grava uma lista de arquivos, para planilha ou para outro programa.

use crate::Hit;
use hectare_core::{Entry, FileKind, Timestamp, Tree};
use jiff::tz::TimeZone;
use serde_json::json;
use std::{
    fs::{self, File},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    process,
};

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
    /// Títulos de nome, pasta, tamanho em bytes, data e tipo.
    pub titles: [String; 5],
    /// Nome de cada tipo, na ordem de [`FileKind::ALL`].
    pub kinds: [String; FileKind::ALL.len()],
}

/// Arquivos a gravar.
#[derive(Clone, Copy, Debug)]
pub struct Export<'a> {
    /// Árvore a que os arquivos pertencem.
    pub tree: &'a Tree,
    /// Arquivos, na ordem em que vão aparecer.
    pub hits: &'a [Hit],
}

impl Export<'_> {
    /// Escreve um CSV que abre direto em uma planilha.
    ///
    /// As datas usam o fuso `zone`. Um texto que a planilha leria como fórmula
    /// ganha um apóstrofo na frente: um nome de arquivo não pode virar conta.
    ///
    /// # Errors
    ///
    /// Os da escrita em `output`.
    pub fn write_csv(
        &self,
        output: &mut impl Write,
        table: &Table,
        zone: &TimeZone,
    ) -> io::Result<()> {
        // Sem esta marca, o Excel troca as letras acentuadas.
        output.write_all("\u{FEFF}".as_bytes())?;
        let line = |output: &mut dyn Write, cells: [&str; 5]| {
            for (index, cell) in cells.into_iter().enumerate() {
                if index > 0 {
                    write!(output, "{}", table.separator)?;
                }
                write_cell(output, cell, table.separator)?;
            }
            output.write_all(b"\r\n")
        };
        line(output, table.titles.each_ref().map(String::as_str))?;
        self.each(|entry, folder| {
            let name = String::from_utf8_lossy(entry.name());
            let size = entry.disk().bytes().to_string();
            let modified = entry.modified().and_then(|time| date(time, zone));
            let kind = &table.kinds[FileKind::of(entry) as usize];
            let cells = [
                &name,
                folder,
                &size,
                modified.as_deref().unwrap_or(""),
                kind,
            ];
            line(output, cells)
        })
    }

    /// Escreve um JSON para outro programa ler. O formato está descrito no
    /// README da fatia.
    ///
    /// # Errors
    ///
    /// Os da escrita em `output`.
    pub fn write_json(&self, output: &mut impl Write) -> io::Result<()> {
        write!(output, "{{\"format\":{JSON_FORMAT},\"files\":[")?;
        let mut is_first = true;
        self.each(|entry, folder| {
            let mut file = json!({
                "name": String::from_utf8_lossy(entry.name()),
                "folder": folder,
                "disk_bytes": entry.disk().bytes(),
                "logical_bytes": entry.logical().bytes(),
                "modified": entry.modified().map(Timestamp::unix),
                "kind": kind_name(FileKind::of(entry)),
                "shared": entry.is_shared(),
            });
            if str::from_utf8(entry.name()).is_err() {
                file["name_bytes"] = entry.name().into();
            }
            output.write_all(if is_first { b"\n" } else { b",\n" })?;
            is_first = false;
            Ok(serde_json::to_writer(&mut *output, &file)?)
        })?;
        output.write_all(b"\n]}\n")
    }

    /// Chama `write` com cada arquivo e a pasta dele. Um que saiu da árvore é
    /// pulado.
    fn each(&self, mut write: impl FnMut(&Entry<'_>, &str) -> io::Result<()>) -> io::Result<()> {
        let separator = if cfg!(windows) { b'\\' } else { b'/' };
        // Vizinhos na lista costumam ser da mesma pasta.
        let mut last = None;
        for hit in self.hits {
            let Some(entry) = self.tree.get(hit.id) else {
                continue;
            };
            let parent = entry.parent();
            if last.as_ref().is_none_or(|(id, _)| *id != parent) {
                let path = parent.and_then(|id| self.tree.path(id, separator));
                let path = String::from_utf8_lossy(&path.unwrap_or_default()).into_owned();
                last = Some((parent, path));
            }
            if let Some((_, folder)) = &last {
                write(&entry, folder)?;
            }
        }
        Ok(())
    }

    /// Grava em `path` com `write`, trocando o arquivo que houver.
    ///
    /// O conteúdo vai antes para um arquivo ao lado. Se algo falhar, o que
    /// existia em `path` continua igual.
    ///
    /// # Errors
    ///
    /// Os de criar, escrever ou renomear o arquivo.
    pub fn save(
        &self,
        path: &Path,
        write: impl FnOnce(&Self, &mut BufWriter<File>) -> io::Result<()>,
    ) -> io::Result<()> {
        let new = temporary(path);
        // Um arquivo da pessoa com este nome não é apagado.
        let mut output = BufWriter::new(File::create_new(&new)?);
        let result = write(self, &mut output)
            .and_then(|()| output.into_inner().map_err(io::IntoInnerError::into_error))
            .and_then(|file| file.sync_all())
            .and_then(|()| fs::rename(&new, path));
        if result.is_err() {
            // O erro que importa é o primeiro.
            let _ = fs::remove_file(&new);
        }
        result
    }
}

/// Arquivo ao lado de `path`, com um nome que ninguém escolheria.
fn temporary(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{}.tmp", process::id()));
    path.with_file_name(name)
}

/// Data e hora em um formato que as planilhas reconhecem em qualquer idioma.
fn date(time: Timestamp, zone: &TimeZone) -> Option<String> {
    let time = jiff::Timestamp::from_second(time.unix()).ok()?;
    let time = zone.to_datetime(time);
    Some(time.strftime("%Y-%m-%d %H:%M:%S").to_string())
}

fn write_cell(output: &mut dyn Write, cell: &str, separator: char) -> io::Result<()> {
    let is_formula = cell.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let needs_quotes = cell.contains([separator, '"', '\n', '\r']);
    let guard = if is_formula { "'" } else { "" };
    if needs_quotes {
        write!(output, "\"{guard}{}\"", cell.replace('"', "\"\""))
    } else {
        write!(output, "{guard}{cell}")
    }
}

const fn kind_name(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Video => "video",
        FileKind::Image => "image",
        FileKind::Audio => "audio",
        FileKind::Document => "document",
        FileKind::Archive => "archive",
        FileKind::Program => "program",
        FileKind::Code => "code",
        FileKind::Other => "other",
    }
}
