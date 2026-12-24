//! Tempo para interpretar registros da MFT, já na memória.

#![allow(missing_docs, reason = "o `criterion` gera funções públicas")]

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use hectare_ntfs::{FileParts, NtfsError, Record};
use hectare_testkit::ntfs::{self, RecordBuilder, Sizes};
use std::{hint::black_box, thread};

const RECORDS: usize = 100_000;
const SIZE: usize = 1024;

/// Uma mistura parecida com a de um disco: pastas, arquivos pequenos, grandes,
/// fragmentados e apagados.
fn table() -> Vec<u8> {
    let mut table = Vec::with_capacity(RECORDS * SIZE);
    for index in 0..RECORDS {
        let name: Vec<u16> = format!("arquivo número {index}.txt")
            .encode_utf16()
            .collect();
        let short: Vec<u16> = "ARQUIV~1.TXT".encode_utf16().collect();
        let builder = RecordBuilder::new(SIZE)
            .information(index as i64, 0x20)
            .file_name(5, &short, 2)
            .file_name(5, &name, 1);
        let sizes = Sizes {
            allocated: 1 << 20,
            logical: 1_000_000,
            ..Sizes::default()
        };
        let pieces: Vec<_> = (1..=index as u64 % 30)
            .map(|piece| (Some(piece * 1000), 8))
            .collect();
        table.extend(match index % 10 {
            0 => builder.dir().build(),
            1 => builder.deleted().build(),
            2 | 3 => builder.resident(0x80, "", &[1; 300]).build(),
            _ => builder
                .non_resident(0x80, "", 0, sizes, &ntfs::runs(&pieces))
                .build(),
        });
    }
    table
}

/// O trabalho da Etapa 5 em cada registro, sem montar a árvore.
fn read(records: &mut [u8], source: &[u8]) -> Result<u64, NtfsError> {
    records.copy_from_slice(source);
    let mut total = 0;
    for bytes in records.as_chunks_mut::<SIZE>().0 {
        let record = Record::parse(bytes)?;
        if !record.in_use() {
            continue;
        }
        total += FileParts::read(&record)?.facts().disk;
        for name in record.names() {
            total += name?.units().map(u64::from).sum::<u64>();
        }
    }
    Ok(total)
}

fn records(criterion: &mut Criterion) {
    let source = table();
    let mut group = criterion.benchmark_group("interpretar");
    group.throughput(Throughput::Bytes(source.len() as u64));
    // Cada thread corrige os registros em blocos, como fará a leitura.
    for threads in [1, 4] {
        let share = RECORDS.div_ceil(threads) * SIZE;
        let mut buffers = vec![vec![0; 256 * SIZE]; threads];
        group.bench_function(format!("{threads} threads"), |bencher| {
            bencher.iter(|| {
                thread::scope(|scope| {
                    for (part, buffer) in source.chunks(share).zip(&mut buffers) {
                        scope.spawn(move || {
                            for block in part.chunks(buffer.len()) {
                                let total = read(&mut buffer[..block.len()], block);
                                assert!(black_box(total).is_ok());
                            }
                        });
                    }
                });
            });
        });
    }
    group.finish();
}

criterion_group!(benches, records);
criterion_main!(benches);
