//! Compara o leitor de NTFS com o sistema, em discos de teste.
//!
//! Os discos são criados pelos roteiros de `ntfs_images/`, no GitHub Actions.
//! `HECTARE_NTFS_IMAGE` é a cópia do disco, e `HECTARE_NTFS_MOUNT`, a pasta em
//! que o mesmo disco está montado.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "são testes")]

use hectare_core::{EntryKind, Timestamp};
use hectare_ntfs::{Body, Boot, FileFacts, FileParts, Kind, NtfsError, Record, runs};
use hectare_scan::{Control, Options, scan};
use std::{collections::BTreeMap, env, fs, path::PathBuf};

/// Registro da pasta raiz. Os anteriores e os seguintes, até o 23, são do
/// próprio NTFS.
const ROOT: u64 = 5;
const FIRST_COMMON: u64 = 24;
/// Arquivo compactado pelo Windows por fora do NTFS.
const WOF: u32 = 0x8000_0017;
/// Marca dos pontos de reanálise que levam a outro lugar.
const NAME_SURROGATE: u32 = 0x2000_0000;

/// Um volume inteiro na memória.
struct Image {
    bytes: Vec<u8>,
    /// Início do volume dentro da cópia do disco.
    start: usize,
    boot: Boot,
}

/// Um arquivo, com tudo que os registros dele dizem.
#[derive(Default)]
struct File {
    sequence: u16,
    parts: FileParts,
    /// Pasta e nome, em UTF-16.
    names: Vec<(u64, u16, Vec<u16>)>,
    records: usize,
    /// Trechos do conteúdo principal, na ordem do arquivo.
    content: Vec<(Option<u64>, u64)>,
    /// Clusters em uso por todos os conteúdos que ficam fora do registro, e o
    /// espaço que os atributos dizem.
    clusters: u64,
    declared: u64,
}

impl Image {
    fn open(path: &str) -> Self {
        let bytes = fs::read(path).unwrap();
        // A cópia começa pelo volume ou por uma tabela com uma partição.
        let start = if bytes[3..11] == *b"NTFS    " {
            0
        } else {
            u32::from_le_bytes(*bytes[454..].first_chunk().unwrap()) as usize * 512
        };
        let boot = Boot::parse(&bytes[start..start + 512]).unwrap();
        Self { bytes, start, boot }
    }

    fn at(&self, offset: u64, len: u64) -> &[u8] {
        &self.bytes[self.start + offset as usize..][..len as usize]
    }

    fn read(&self, content: &[(Option<u64>, u64)], len: u64) -> Vec<u8> {
        let cluster = u64::from(self.boot.cluster_size);
        let mut output = Vec::new();
        for &(start, clusters) in content {
            match start {
                Some(start) => {
                    output.extend_from_slice(self.at(start * cluster, clusters * cluster));
                }
                None => output.resize(output.len() + (clusters * cluster) as usize, 0),
            }
        }
        output.truncate(len as usize);
        output
    }

    /// Todos os registros da MFT, ainda com as marcas de setor.
    fn table(&self) -> Vec<u8> {
        let size = u64::from(self.boot.record_size);
        let mut first = self.at(self.boot.mft_offset, size).to_vec();
        let record = Record::parse(&mut first).unwrap();
        let mut file = File::default();
        file.add(&record).unwrap();
        self.read(&file.content, file.parts.facts().logical)
    }

    /// Os arquivos em uso, pelo número do registro principal.
    fn files(&self) -> BTreeMap<u64, File> {
        let mut table = self.table();
        let mut files: BTreeMap<u64, File> = BTreeMap::new();
        let mut extensions = Vec::new();
        for (index, bytes) in table
            .chunks_exact_mut(self.boot.record_size as usize)
            .enumerate()
        {
            // Registros que ainda não foram usados podem estar em branco.
            if bytes.iter().all(|&byte| byte == 0) {
                continue;
            }
            let record = match Record::parse(bytes) {
                Ok(record) if record.in_use() => record,
                Ok(_) => continue,
                Err(error) => panic!("registro {index}: {error}"),
            };
            match record.base() {
                None => {
                    let file = files.entry(index as u64).or_default();
                    file.sequence = record.sequence();
                    file.add(&record).unwrap();
                }
                Some(base) => {
                    let mut part = File::default();
                    part.add(&record).unwrap();
                    extensions.push((base, part));
                }
            }
        }
        for (base, part) in extensions {
            let file = files.get_mut(&base.index()).expect("continuação sem dono");
            assert_eq!(file.sequence, base.sequence(), "continuação de outro dono");
            file.join(part);
        }
        files
    }
}

impl File {
    fn add(&mut self, record: &Record<'_>) -> Result<(), NtfsError> {
        self.parts.join(&FileParts::read(record)?);
        self.records += 1;
        for name in record.names() {
            let name = name?;
            let units = name.units().collect();
            let parent = (name.parent.index(), name.parent.sequence());
            self.names.push((parent.0, parent.1, units));
        }
        for attribute in record.attributes() {
            let attribute = attribute?;
            let Body::NonResident(extent) = attribute.body else {
                continue;
            };
            if attribute.kind != Kind::DATA {
                continue;
            }
            self.declared += extent.size.map_or(0, |size| size.disk);
            for run in runs(extent.runs) {
                let run = run?;
                self.clusters += run.start.map_or(0, |_| run.clusters);
                if attribute.name.is_empty() {
                    self.content.push((run.start, run.clusters));
                }
            }
        }
        Ok(())
    }

    /// Junta uma continuação. O NTFS as cria na ordem do arquivo.
    fn join(&mut self, other: Self) {
        self.parts.join(&other.parts);
        self.records += other.records;
        self.names.extend(other.names);
        self.content.extend(other.content);
        self.clusters += other.clusters;
        self.declared += other.declared;
    }
}

/// Caminhos do volume, com `/` entre os nomes. Deixa de fora o que é do NTFS.
fn paths(files: &BTreeMap<u64, File>) -> BTreeMap<String, (u64, FileFacts)> {
    fn dir_path(files: &BTreeMap<u64, File>, index: u64, sequence: u16) -> Option<String> {
        if index == ROOT {
            return Some(String::new());
        }
        // Exclui os arquivos do NTFS, que ficam todos em `$Extend`.
        if index < FIRST_COMMON {
            return None;
        }
        let dir = &files[&index];
        assert_eq!(dir.sequence, sequence, "a pasta-mãe foi reaproveitada");
        let [(parent, sequence, name)] = &dir.names[..] else {
            panic!("uma pasta tem um só nome");
        };
        let above = dir_path(files, *parent, *sequence)?;
        Some(format!("{above}{}/", show(name)))
    }

    let mut paths = BTreeMap::new();
    for (&index, file) in files.range(FIRST_COMMON..) {
        for (parent, sequence, name) in &file.names {
            if let Some(dir) = dir_path(files, *parent, *sequence) {
                let path = format!("{dir}{}", show(name));
                let repeated = paths.insert(path, (index, file.parts.facts()));
                assert!(repeated.is_none(), "dois arquivos com o mesmo nome");
            }
        }
    }
    paths.retain(|path, _| !of_the_system(path));
    paths
}

/// Pastas em que o próprio Windows mexe e que nem o administrador lê.
fn of_the_system(path: &str) -> bool {
    path.starts_with("System Volume Information") || path.starts_with("$RECYCLE.BIN")
}

/// Texto que distingue também as metades soltas de pares do UTF-16.
fn show(name: &[u16]) -> String {
    char::decode_utf16(name.iter().copied())
        .map(|unit| match unit {
            Ok(letter) => letter.to_string(),
            Err(half) => format!("<{:x}>", half.unpaired_surrogate()),
        })
        .collect()
}

fn show_bytes(name: &[u8]) -> String {
    let mut text = String::new();
    for chunk in name.utf8_chunks() {
        text.push_str(chunk.valid());
        for (index, &byte) in chunk.invalid().iter().enumerate() {
            // Metades soltas ocupam três bytes, que chegam um de cada vez.
            assert!(index == 0, "bytes soltos juntos");
            text.push_str(&format!("[{byte:x}]"));
        }
    }
    text.replace("[ed][a0][be]", "<d83e>")
}

fn unix(modified: i64) -> Option<Timestamp> {
    Timestamp::from_unix(modified.div_euclid(10_000_000) - 11_644_473_600)
}

fn disk() -> (Image, PathBuf) {
    let variable = |name: &str| env::var(name).expect("falta preparar o disco de teste");
    let image = Image::open(&variable("HECTARE_NTFS_IMAGE"));
    (image, variable("HECTARE_NTFS_MOUNT").into())
}

#[test]
#[ignore = "exige um disco de teste, criado no GitHub Actions"]
fn reader_and_system_agree() {
    let (image, mount) = disk();
    let files = image.files();
    let expected = paths(&files);

    let result = scan(&mount, &Options::default(), &Control::default()).unwrap();
    let mut seen = BTreeMap::new();
    let mut stack = vec![(result.tree.root().id(), String::new())];
    while let Some((dir, above)) = stack.pop() {
        for entry in result.tree.children(dir) {
            let path = format!("{above}{}", show_bytes(entry.name()));
            if of_the_system(&path) {
                continue;
            }
            if entry.kind() == EntryKind::Dir {
                stack.push((entry.id(), format!("{path}/")));
            }
            seen.insert(path, entry);
        }
    }
    let differences: Vec<_> = expected
        .keys()
        .filter(|path| !seen.contains_key(*path))
        .chain(seen.keys().filter(|path| !expected.contains_key(*path)))
        .collect();
    assert!(differences.is_empty(), "nomes diferentes: {differences:?}");

    // Um arquivo com vários nomes conta em um só deles, então a comparação
    // soma os nomes.
    let mut sums: BTreeMap<u64, (u64, u64)> = BTreeMap::new();
    let mut wrong = Vec::new();
    for (path, (index, facts)) in &expected {
        let entry = &seen[path];
        let is_link = facts
            .reparse_tag
            .is_some_and(|tag| tag & NAME_SURROGATE != 0);
        let kind = match facts.attributes & 0x10 {
            _ if is_link => EntryKind::Link,
            0 => EntryKind::File,
            _ => EntryKind::Dir,
        };
        if entry.kind() != kind {
            wrong.push(format!("{path}: {:?} e {kind:?}", entry.kind()));
        }
        if kind == EntryKind::Dir {
            continue;
        }
        if entry.modified() != unix(facts.modified) {
            wrong.push(format!("{path}: data {:?} e {facts:?}", entry.modified()));
        }
        let sum = sums.entry(*index).or_default();
        sum.0 += entry.logical().bytes();
        sum.1 += entry.disk().bytes();
    }
    for (path, (index, facts)) in &expected {
        let Some(sum) = sums.remove(index) else {
            continue;
        };
        // O Linux conta o espaço em blocos de 512 bytes. O Windows arredonda
        // para clusters os arquivos que ele compacta por fora do NTFS.
        let unit = match facts.reparse_tag {
            _ if cfg!(not(windows)) => 512,
            Some(WOF) => u64::from(image.boot.cluster_size),
            _ => 1,
        };
        if sum != (facts.logical, facts.disk.next_multiple_of(unit)) {
            wrong.push(format!("{path}: sistema {sum:?}, leitor {facts:?}"));
        }
    }
    let total = wrong.len();
    wrong.truncate(12);
    assert!(
        wrong.is_empty(),
        "{total} diferenças:\n{}",
        wrong.join("\n")
    );
    println!("{} nomes iguais", expected.len());
}

#[test]
#[ignore = "exige um disco de teste, criado no GitHub Actions"]
fn run_lists_find_the_content() {
    let (image, mount) = disk();
    let files = image.files();
    for (index, file) in &files {
        let clusters = file.clusters * u64::from(image.boot.cluster_size);
        // O NTFS marca os clusters ruins do disco em um arquivo próprio, com um
        // fluxo do tamanho do volume e sem espaço nenhum.
        if *index != 8 {
            assert_eq!(
                clusters, file.declared,
                "registro {index}: {:?}",
                file.names
            );
        }
    }
    let paths = paths(&files);
    let (one, _) = paths["comum"];
    let mut checked = 0;
    for (path, (index, facts)) in &paths {
        let file = &files[index];
        let plain = facts.attributes & 0x4A10 == 0 && facts.reparse_tag.is_none();
        if plain && !file.content.is_empty() && !path.contains('<') {
            let found = image.read(&file.content, facts.logical);
            let real = fs::read(mount.join(path)).unwrap();
            assert!(found == real, "conteúdo diferente: {path}");
            checked += 1;
        }
    }
    assert!(checked > 100 && !files[&one].content.is_empty());
}

/// Sem isto, um caso que deixasse de ser criado passaria despercebido.
#[test]
#[ignore = "exige um disco de teste, criado no GitHub Actions"]
fn the_disk_has_the_rare_cases() {
    let (image, _) = disk();
    let files = image.files();
    let paths = paths(&files);
    let facts = |path: &str| paths[path].1;
    let file = |path: &str| &files[&paths[path].0];
    let cluster = u64::from(image.boot.cluster_size);

    assert_eq!(facts("vazio").disk, 0);
    assert!(file("pequeno").content.is_empty());
    let names = &file("nomes/original").names;
    assert!(names.len() > 200 && file("nomes/original").records > 1);
    let hole = facts("so buraco");
    assert!(hole.disk == 0 && hole.logical > 0);

    // Conteúdo de 50.000 bytes em um fluxo extra.
    let extra = facts("fluxo extra").extra_streams;
    let expected = 50_000u64.next_multiple_of(cluster);
    if cfg!(windows) {
        assert_eq!(extra, expected + 8);
        assert_eq!(facts("wof").reparse_tag, Some(WOF));
        assert!((1..facts("wof").logical).contains(&facts("wof").disk));
        let compressed = facts("compactado");
        assert!((1..compressed.logical).contains(&compressed.disk));
        assert!(file("esparso com muitas ilhas").records > 1);
        let pieces = file("fragmentado").content.len();
        assert!(pieces > 100, "só {pieces} trechos");
        assert_eq!(facts("juncao").reparse_tag, Some(0xA000_0003));
        assert_eq!(facts("link de arquivo").reparse_tag, Some(0xA000_000C));
        let reused = files
            .range(FIRST_COMMON..)
            .filter(|(_, file)| file.sequence > 1);
        assert!(reused.count() > 1000);
    } else {
        assert_eq!(extra, expected);
        assert!(file("ilhas").content.len() > 1000);
    }
    println!(
        "registros de {} bytes, {} arquivos, ilhas em {} registros",
        image.boot.record_size,
        files.len(),
        files.values().map(|file| file.records).max().unwrap(),
    );
}
