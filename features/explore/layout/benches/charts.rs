//! Tempo do cálculo dos gráficos, com árvores do tamanho de um disco.

#![allow(missing_docs, reason = "o `criterion` gera funções públicas")]

use criterion::{Criterion, criterion_group, criterion_main};
use hectare_core::{Tree, TreeError};
use hectare_testkit::{
    large::LargeTree,
    nested::{self, file},
};
use hectare_viz::{
    ColorBy, Point, Rect, SunburstOptions, TreemapOptions, sunburst, tones, treemap,
};
use std::{hint::black_box, time::Duration};

const SCREEN_4K: Rect = Rect::from_size(3840.0, 2160.0);

fn charts(criterion: &mut Criterion) {
    if let Err(error) = measure(criterion) {
        panic!("{error}");
    }
}

/// Uma pasta com `count` arquivos de tamanhos variados.
fn wide(count: u64) -> Result<Tree, TreeError> {
    let size = |index: u64| 1_000 + (index.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 48);
    let files: Vec<_> = (0..count)
        .map(|index| file(&format!("{index:07}.jpg"), size(index)))
        .collect();
    nested::tree(&files)
}

fn measure(criterion: &mut Criterion) -> Result<(), TreeError> {
    let options = TreemapOptions::default();
    let disk = LargeTree::new(3_300_000, 42).build()?;
    let root = disk.root().id();
    let mut group = criterion.benchmark_group("3,3 milhões de itens");
    group
        .sample_size(20)
        .measurement_time(Duration::from_secs(3));
    let draw = || treemap(&disk, root, SCREEN_4K, &options);
    if let Some(chart) = draw() {
        println!("retângulos: {}", chart.cells().len());
        group.bench_function("treemap em 4K", |bencher| bencher.iter(draw));
        group.bench_function("tipo que mais pesa em cada pasta", |bencher| {
            bencher.iter(|| tones(&disk, &chart, ColorBy::Kind));
        });
        group.bench_function("cores por nível", |bencher| {
            bencher.iter(|| tones(&disk, &chart, ColorBy::Depth));
        });
    }
    let options = SunburstOptions::default();
    let draw = || sunburst(&disk, root, 1_000.0, &options);
    println!("fatias: {}", draw().map_or(0, |chart| chart.cells().len()));
    group.bench_function("sunburst", |bencher| bencher.iter(draw));
    group.finish();

    let mut group = criterion.benchmark_group("uma pasta só");
    group
        .sample_size(20)
        .measurement_time(Duration::from_secs(3));
    let options = TreemapOptions::default();
    for (name, count) in [
        ("9.999 arquivos", 9_999),
        ("1 milhão de arquivos", 1_000_000),
    ] {
        let tree = wide(count)?;
        let root = tree.root().id();
        let draw = || treemap(&tree, root, SCREEN_4K, &options);
        group.bench_function(format!("treemap, {name}"), |bencher| bencher.iter(draw));
        let Some(chart) = draw() else { continue };
        println!("retângulos: {}", chart.cells().len());
        // O último retângulo fica no canto oposto: é o pior caso da busca.
        let corner = Point {
            x: 3839.9,
            y: 2159.9,
        };
        group.bench_function(format!("item sob o mouse, {name}"), |bencher| {
            bencher.iter(|| chart.hit(black_box(corner)).map(|cell| cell.key));
        });
    }
    group.finish();
    Ok(())
}

criterion_group!(benches, charts);
criterion_main!(benches);
