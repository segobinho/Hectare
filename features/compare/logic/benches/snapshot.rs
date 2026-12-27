//! Tempo de salvar, abrir e comparar, com árvores do tamanho de um disco.

#![allow(missing_docs, reason = "o `criterion` gera funções públicas")]

use criterion::{Criterion, criterion_group, criterion_main};
use hectare_core::{ByteSize, Timestamp, Tree, TreeError};
use hectare_snapshot::{Case, Comparison, Details, VolumeInfo, read, write};
use hectare_testkit::nested::{self, dir, file};
use std::{
    hint::black_box,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

/// Árvore com `count` arquivos, 30 por pasta, e um em cada `changed` diferente.
fn disk(count: usize, changed: usize) -> Result<Tree, TreeError> {
    let folders: Vec<_> = (0..count.div_ceil(30))
        .map(|folder| {
            let files = folder * 30..count.min((folder + 1) * 30);
            let size = |index: usize| (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 34;
            let files = files.map(|index| {
                let grown = if index.is_multiple_of(changed) {
                    4096
                } else {
                    0
                };
                file(&format!("Relatório_{index:08}.pdf"), size(index) + grown)
            });
            dir(&format!("pasta {folder}"), files.collect())
        })
        .collect();
    nested::tree(&folders)
}

fn measure(criterion: &mut Criterion) -> Result<(), Box<dyn std::error::Error>> {
    let cancel = AtomicBool::new(false);
    let details = Details {
        taken: Timestamp::LAST,
        volume: VolumeInfo {
            id: Some(1),
            space: Some((ByteSize::new(2), ByteSize::new(1))),
        },
    };
    for (title, count) in [("1 milhão", 1_000_000), ("3,3 milhões", 3_300_000)] {
        let (before, after) = (
            Arc::new(disk(count, usize::MAX)?),
            Arc::new(disk(count, 100)?),
        );
        let mut saved = Vec::new();
        write(&before, details, &mut saved)?;
        println!("{title}: {:.1} MB", saved.len() as f64 / 1e6);
        let mut group = criterion.benchmark_group(title);
        group
            .sample_size(10)
            .measurement_time(Duration::from_secs(5));
        group.bench_function("salvar", |bencher| {
            bencher.iter(|| {
                let mut output = Vec::with_capacity(saved.len());
                write(&before, details, &mut output).map(|()| output.len())
            });
        });
        group.bench_function("abrir", |bencher| {
            bencher.iter(|| black_box(read(&mut &saved[..], &cancel).is_ok()));
        });
        group.bench_function("comparar", |bencher| {
            bencher.iter(|| {
                let (before, after) = (Arc::clone(&before), Arc::clone(&after));
                black_box(Comparison::new(before, after, Case::Ignored, &cancel))
            });
        });
        group.finish();
    }
    Ok(())
}

fn all(criterion: &mut Criterion) {
    if let Err(error) = measure(criterion) {
        eprintln!("erro: {error}");
    }
}

criterion_group!(benches, all);
criterion_main!(benches);
