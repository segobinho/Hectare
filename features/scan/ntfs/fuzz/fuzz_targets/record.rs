//! Um registro qualquer nunca causa pânico, e tudo que sai dele é coerente.
#![no_main]

use hectare_ntfs::{Body, FileParts, Record, runs};
use libfuzzer_sys::fuzz_target;

/// Prepara as marcas de setor. Sem isso, quase nenhum dado aleatório passaria
/// da primeira conferência.
fn seal(bytes: &mut [u8]) {
    let blocks = bytes.len() / 512;
    bytes[..8].copy_from_slice(b"FILE\x30\0\0\0");
    bytes[6] = blocks as u8 + 1;
    let mark = [bytes[48], bytes[49]];
    for block in 1..=blocks {
        bytes[block * 512 - 2..][..2].copy_from_slice(&mark);
    }
}

fuzz_target!(|data: &[u8]| {
    // O primeiro byte escolhe entre os bytes como vieram e um registro com as
    // marcas certas.
    let Some((&choice, data)) = data.split_first() else {
        return;
    };
    let mut bytes = data.to_vec();
    if choice % 4 != 0 {
        bytes.resize(if choice % 4 == 1 { 4096 } else { 1024 }, 0);
        seal(&mut bytes);
    }
    let len = bytes.len();
    let Ok(record) = Record::parse(&mut bytes) else {
        return;
    };
    if let Ok(parts) = FileParts::read(&record) {
        let facts = parts.facts();
        let mut twice = parts;
        twice.join(&parts);
        assert!(twice.facts().logical >= facts.logical);
        // Se tudo foi lido sem erro, os nomes também são.
        assert!(record.names().all(|name| name.is_ok()));
    }
    for name in record.names().flatten() {
        assert!((1..=255).contains(&name.units().count()));
    }
    // Todo atributo ocupa espaço, então a lista termina.
    assert!(record.attributes().count() <= len / 16 + 1);
    for attribute in record.attributes().flatten() {
        if let Body::NonResident(extent) = attribute.body {
            assert!(runs(extent.runs).count() <= extent.runs.len() + 1);
        }
    }
});
