//! Tempo das buscas e das somas, com árvores do tamanho de um disco.

#![allow(missing_docs, reason = "o `criterion` gera funções públicas")]

use criterion::{Criterion, criterion_group, criterion_main};
use hectare_analyze::{Cancel, Filter, largest, search, summarize};
use hectare_core::{Timestamp, Tree, TreeError};
use hectare_testkit::nested::{self, dir, file};
use std::{hint::black_box, time::Duration};

/// Árvore com `count` arquivos, 300 por pasta. `accents` por cento dos nomes
/// têm acento.
fn disk(count: usize, accents: usize) -> Result<Tree, TreeError> {
    let plain = ["Relatorio", "praia", "IMG", "setup", "x86_module"];
    let accented = ["Relatório", "Ação", "São João", "módulo", "índice"];
    let extensions = ["mp4", "jpg", "dll", "js", "txt"];
    let name = |index: usize| {
        let words = if index % 100 < accents {
            accented
        } else {
            plain
        };
        let (word, extension) = (words[index % 5], extensions[index / 5 % 5]);
        format!("{word}_{index:08}.{extension}")
    };
    let folders: Vec<_> = (0..count.div_ceil(300))
        .map(|folder| {
            let files = folder * 300..count.min((folder + 1) * 300);
            let size = |index: usize| (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 34;
            let files = files.map(|index| file(&name(index), size(index)));
            dir(&format!("pasta {folder}"), files.collect())
        })
        .collect();
    nested::tree(&folders)
}

fn measure(criterion: &mut Criterion) -> Result<(), TreeError> {
    let (now, cancel) = (Timestamp::LAST, Cancel::default());
    for (title, count, accents) in [
        ("1 milhão, 5% com acento", 1_000_000, 5),
        ("1 milhão, todos com acento", 1_000_000, 100),
        ("3,3 milhões, 5% com acento", 3_300_000, 5),
    ] {
        let tree = disk(count, accents)?;
        let mut group = criterion.benchmark_group(title);
        group
            .sample_size(20)
            .measurement_time(Duration::from_secs(3));
        for name in ["", "a", "relatorio", "zzz"] {
            let filter = Filter {
                name: name.to_owned(),
                ..Filter::default()
            };
            group.bench_function(format!("busca {name:?}"), |bencher| {
                bencher.iter(|| black_box(search(&tree, &filter, now, &cancel)));
            });
        }
        group.bench_function("maiores", |bencher| {
            bencher.iter(|| black_box(largest(&tree, 1_000, &cancel)));
        });
        group.bench_function("tipos e idade", |bencher| {
            bencher.iter(|| black_box(summarize(&tree, now, &cancel)));
        });
        group.finish();
    }
    Ok(())
}

fn benches(criterion: &mut Criterion) {
    if let Err(error) = measure(criterion) {
        panic!("{error}");
    }
}

criterion_group!(all, benches);
criterion_main!(all);
