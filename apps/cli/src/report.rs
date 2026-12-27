//! Resultado da varredura em texto e em JSON.

use hectare_core::{Completeness, Direction, Entry, EntryKind, SortKey, Timestamp};
use hectare_scan::{
    FallbackReason, IssueKind, Media, Operation, Progress, Scan, UsedEngine, Volume,
};
use serde_json::{Value, json};
use std::{
    io::{self, Write},
    time::Duration,
};

#[cfg(test)]
mod tests;

/// Versão do formato JSON. Muda quando um campo sai ou muda de sentido.
const JSON_FORMAT: u32 = 1;

/// Quantos problemas o texto mostra. O JSON traz todos os que têm detalhes.
const SHOWN_ISSUES: usize = 5;

/// Uma linha com o andamento.
pub(crate) fn progress_line(progress: &Progress) -> String {
    let path = progress.current.as_deref().map(|path| {
        // Mostra o fim do caminho, que é a parte que muda.
        let path: Vec<char> = printable(&path.to_string_lossy()).chars().collect();
        path[path.len().saturating_sub(40)..]
            .iter()
            .collect::<String>()
    });
    format!(
        "{} itens, {}  {}",
        progress.items,
        progress.disk,
        path.unwrap_or_default()
    )
}

/// Escreve o resultado para uma pessoa ler.
pub(crate) fn write_text(
    output: &mut impl Write,
    scan: &Scan,
    top: usize,
    elapsed: Duration,
) -> io::Result<()> {
    let root = scan.tree.root();
    writeln!(output, "{}", readable(root.name()))?;
    writeln!(
        output,
        "{} em disco, {} de conteúdo, {} arquivos, {} pastas, {:.2} s",
        root.disk(),
        root.logical(),
        root.file_count(),
        root.dir_count(),
        elapsed.as_secs_f64()
    )?;
    writeln!(output)?;
    let entries = largest(scan);
    for entry in entries.iter().take(top) {
        let mark = match entry.kind() {
            EntryKind::Dir if cfg!(windows) => "\\",
            EntryKind::Dir => "/",
            EntryKind::Link => " (link)",
            EntryKind::File | EntryKind::Other => "",
        };
        let partial = match entry.completeness() {
            _ if entry.is_ignored() => " (ignorada)",
            Completeness::Complete => "",
            Completeness::PartialBelow | Completeness::Partial => " (incompleta)",
        };
        let attributes = entry.attributes();
        let special = if attributes.online_only {
            " (na nuvem)"
        } else if attributes.compressed {
            " (compactado)"
        } else {
            ""
        };
        let size = entry.disk().to_string();
        let name = readable(entry.name());
        writeln!(output, "{size:>10}  {name}{mark}{partial}{special}")?;
    }
    let hidden = entries.len().saturating_sub(top);
    if hidden > 0 {
        writeln!(output, "            e mais {hidden}")?;
    }
    write_notes(output, scan)
}

/// Diz como a varredura foi feita e o que ficou de fora.
pub(crate) fn write_notes(output: &mut impl Write, scan: &Scan) -> io::Result<()> {
    if let Some(reason) = scan.fallback {
        writeln!(output, "\nVarredura pasta por pasta: {reason}.")?;
        if reason == FallbackReason::Denied {
            writeln!(output, "Para o Windows pedir a permissão, use --elevate.")?;
        }
    }
    if scan.estimates.disk {
        writeln!(output, "\nO tamanho em disco é estimado neste sistema.")?;
    }
    if scan.estimates.hard_links {
        writeln!(
            output,
            "Arquivos com vários nomes podem contar mais de uma vez."
        )?;
    }
    let total = scan.issues.total();
    if total == 0 {
        return Ok(());
    }
    writeln!(output, "\n{total} itens não puderam ser lidos:")?;
    for issue in scan.issues.details().iter().take(SHOWN_ISSUES) {
        let reason = match issue.kind {
            IssueKind::Denied => "acesso negado",
            IssueKind::Failed => "falha na leitura",
            IssueKind::Unrecorded => "motivo não guardado",
        };
        let path = printable(&issue.path.to_string_lossy());
        writeln!(output, "  {path} ({reason})")?;
    }
    if total > SHOWN_ISSUES as u64 {
        writeln!(output, "  e mais {}", total - SHOWN_ISSUES as u64)?;
    }
    Ok(())
}

/// Escreve o resultado para outro programa ler. O formato está descrito em
/// `apps/cli/README.md`.
pub(crate) fn write_json(
    output: &mut impl Write,
    scan: &Scan,
    top: usize,
    elapsed: Duration,
) -> io::Result<()> {
    let entries: Vec<_> = largest(scan).iter().take(top).map(entry_json).collect();
    let issues = &scan.issues;
    let details: Vec<_> = issues
        .details()
        .iter()
        .map(|issue| {
            json!({
                "path": issue.path.to_string_lossy(),
                "operation": match issue.operation {
                    Operation::ListDir => "list_dir",
                    Operation::ReadItem => "read_item",
                    Operation::ReadRecord => "read_record",
                },
                "kind": match issue.kind {
                    IssueKind::Denied => "denied",
                    IssueKind::Failed => "failed",
                    IssueKind::Unrecorded => "unrecorded",
                },
                "os_code": issue.code,
            })
        })
        .collect();
    let report = json!({
        "format": JSON_FORMAT,
        "elapsed_ms": u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
        "engine": match scan.engine {
            UsedEngine::Folders => "folders",
            UsedEngine::Mft => "mft",
        },
        "fallback": scan.fallback.map(fallback_name),
        "estimated": {
            "disk": scan.estimates.disk,
            "hard_links": scan.estimates.hard_links,
        },
        "root": entry_json(&scan.tree.root()),
        "entries": entries,
        "issues": {
            "denied": issues.denied(),
            "failed": issues.failed(),
            "vanished": issues.vanished(),
            "details": details,
        },
    });
    serde_json::to_writer_pretty(&mut *output, &report)?;
    writeln!(output)
}

/// Escreve um disco por linha.
pub(crate) fn write_volumes_text(output: &mut impl Write, volumes: &[Volume]) -> io::Result<()> {
    for volume in volumes {
        let media = match volume.media {
            Media::Ssd => "SSD",
            Media::Hdd => "HD",
            Media::Network => "rede",
            Media::Unknown => "disco",
        };
        let label = volume.label.as_ref().map_or_else(String::new, |label| {
            format!("  {}", printable(&label.to_string_lossy()))
        });
        writeln!(
            output,
            "{}  {} livres de {}  {media}, {}{label}",
            printable(&volume.root.to_string_lossy()),
            volume.free,
            volume.total,
            printable(&volume.file_system),
        )?;
    }
    Ok(())
}

/// Escreve os discos para outro programa ler.
pub(crate) fn write_volumes_json(output: &mut impl Write, volumes: &[Volume]) -> io::Result<()> {
    let list: Vec<_> = volumes
        .iter()
        .map(|volume| {
            json!({
                "root": volume.root.to_string_lossy(),
                "label": volume.label.as_ref().map(|label| label.to_string_lossy()),
                "file_system": volume.file_system,
                "total_bytes": volume.total.bytes(),
                "free_bytes": volume.free.bytes(),
                "media": match volume.media {
                    Media::Ssd => "ssd",
                    Media::Hdd => "hdd",
                    Media::Network => "network",
                    Media::Unknown => "unknown",
                },
            })
        })
        .collect();
    let report = json!({ "format": JSON_FORMAT, "volumes": list });
    serde_json::to_writer_pretty(&mut *output, &report)?;
    writeln!(output)
}

const fn fallback_name(reason: FallbackReason) -> &'static str {
    match reason {
        FallbackReason::Unsupported => "unsupported",
        FallbackReason::NotNtfs => "not_ntfs",
        FallbackReason::Denied => "denied",
        FallbackReason::Refused => "refused",
        FallbackReason::Helper(_) => "helper_failed",
        FallbackReason::Read(_) => "read_failed",
        FallbackReason::Inconsistent => "inconsistent",
    }
}

fn entry_json(entry: &Entry<'_>) -> Value {
    let mut value = json!({
        "name": String::from_utf8_lossy(entry.name()),
        "kind": match entry.kind() {
            EntryKind::File => "file",
            EntryKind::Dir => "dir",
            EntryKind::Link => "link",
            EntryKind::Other => "other",
        },
        "disk_bytes": entry.disk().bytes(),
        "logical_bytes": entry.logical().bytes(),
        "modified": entry.modified().map(Timestamp::unix),
        "shared": entry.is_shared(),
        "complete": entry.completeness() == Completeness::Complete,
    });
    if entry.kind() == EntryKind::Dir {
        value["files"] = entry.file_count().into();
        value["dirs"] = entry.dir_count().into();
        value["ignored"] = entry.is_ignored().into();
    }
    if entry.kind() == EntryKind::File {
        value["online_only"] = entry.attributes().online_only.into();
        value["compressed"] = entry.attributes().compressed.into();
    }
    if std::str::from_utf8(entry.name()).is_err() {
        value["name_bytes"] = entry.name().into();
    }
    value
}

fn largest(scan: &Scan) -> Vec<Entry<'_>> {
    let root = scan.tree.root().id();
    scan.tree
        .sorted_children(root, SortKey::Disk, Direction::Descending)
}

fn readable(name: &[u8]) -> String {
    printable(&String::from_utf8_lossy(name))
}

/// Troca caracteres de controle, que poderiam comandar o terminal.
pub(crate) fn printable(text: &str) -> String {
    let mut clean = String::with_capacity(text.len());
    for letter in text.chars() {
        if letter.is_control() {
            clean.extend(letter.escape_default());
        } else {
            clean.push(letter);
        }
    }
    clean
}
