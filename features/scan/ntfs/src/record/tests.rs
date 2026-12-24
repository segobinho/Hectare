use super::{FileRef, Record};
use crate::{Attribute, Body, FileParts, Kind, NtfsError, StreamSize, runs};
use hectare_testkit::ntfs::{self, RecordBuilder, Sizes};
use proptest::{collection::vec, prelude::*};

const PARENT: u64 = 7 << 48 | 5;

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Um registro com um atributo de cada tipo.
fn complete() -> RecordBuilder {
    let sizes = Sizes {
        allocated: 8192,
        logical: 5000,
        ..Sizes::default()
    };
    RecordBuilder::new(1024)
        .information(1, 0x20)
        .file_name(PARENT, &units("NOMELO~1"), 2)
        .file_name(PARENT, &units("nome longo"), 1)
        .non_resident(0x80, "", 0, sizes, &ntfs::runs(&[(Some(9), 2)]))
        .resident(0x80, "extra", b"abc")
        .resident(0xC0, "", &3u32.to_le_bytes())
}

#[test]
fn reads_the_header() {
    let mut bytes = RecordBuilder::new(1024)
        .sequence(9)
        .dir()
        .extends(PARENT)
        .build();
    let record = Record::parse(&mut bytes).unwrap();
    assert!(record.in_use() && record.is_dir());
    assert_eq!(record.sequence(), 9);
    let base = record.base().unwrap();
    assert_eq!((base.index(), base.sequence()), (5, 7));
    assert_eq!(base, FileRef::from_raw(PARENT));

    let mut bytes = RecordBuilder::new(4096).deleted().build();
    let record = Record::parse(&mut bytes).unwrap();
    assert!(!record.in_use() && !record.is_dir());
    assert_eq!(record.base(), None);
    assert_eq!(record.attributes().count(), 0);
}

#[test]
fn reads_attributes_in_order() {
    let mut bytes = complete().build();
    let record = Record::parse(&mut bytes).unwrap();
    let all: Vec<_> = record.attributes().map(Result::unwrap).collect();
    let kinds: Vec<_> = all.iter().map(|attribute| attribute.kind.0).collect();
    assert_eq!(kinds, [0x10, 0x30, 0x30, 0x80, 0x80, 0xC0]);

    let Body::NonResident(extent) = all[3].body else {
        panic!("o conteúdo principal está fora do registro");
    };
    let size = StreamSize {
        logical: 5000,
        disk: 8192,
    };
    assert_eq!(extent.size, Some(size));
    assert_eq!((extent.first_cluster, extent.initialized), (0, 5000));
    let run = runs(extent.runs).next().unwrap().unwrap();
    assert_eq!((run.start, run.clusters), (Some(9), 2));

    let extra = Attribute {
        kind: Kind::DATA,
        name: b"e\0x\0t\0r\0a\0",
        body: Body::Resident(b"abc"),
    };
    assert_eq!(all[4], extra);
}

#[test]
fn skips_dos_names() {
    let mut bytes = complete().build();
    let record = Record::parse(&mut bytes).unwrap();
    let names: Vec<_> = record.names().map(Result::unwrap).collect();
    assert_eq!(names.len(), 1);
    assert_eq!(names[0].units().collect::<Vec<_>>(), units("nome longo"));
    assert_eq!(names[0].parent.index(), 5);
}

#[test]
fn refuses_what_is_not_a_record() {
    let mut bytes = complete().build();
    bytes[..4].copy_from_slice(b"BAAD");
    assert_eq!(Record::parse(&mut bytes).err(), Some(NtfsError::Signature));
    let mut empty = [0; 1024];
    assert_eq!(Record::parse(&mut empty).err(), Some(NtfsError::Signature));

    let mut bytes = complete().build();
    bytes[24..28].copy_from_slice(&1025u32.to_le_bytes());
    assert_eq!(Record::parse(&mut bytes).err(), Some(NtfsError::Header));
}

/// Em um registro de 1 KB, o primeiro atributo começa no byte 56.
#[test]
fn a_bad_attribute_ends_the_list_with_an_error() {
    let cases: [(usize, &[u8]); 7] = [
        // Tamanho zero, menor que o cabeçalho e maior que o registro.
        (60, &0u32.to_le_bytes()),
        (60, &8u32.to_le_bytes()),
        (60, &u32::MAX.to_le_bytes()),
        // Nem dentro nem fora do registro.
        (64, &[2]),
        // Nome, valor e posição do valor fora do atributo.
        (65, &[200]),
        (72, &200u32.to_le_bytes()),
        (76, &u16::MAX.to_le_bytes()),
    ];
    for (at, value) in cases {
        let mut bytes = complete().build();
        bytes[at..at + value.len()].copy_from_slice(value);
        let record = Record::parse(&mut bytes).unwrap();
        let all: Vec<_> = record.attributes().collect();
        assert_eq!(all, [Err(NtfsError::Attribute)], "byte {at}");
        assert_eq!(FileParts::read(&record), Err(NtfsError::Attribute));
        assert!(record.names().any(|name| name.is_err()));
    }
}

#[test]
fn a_list_without_an_end_is_an_error() {
    let mut bytes = complete().build();
    let used = u32::from_le_bytes(*bytes[24..].first_chunk().unwrap());
    // Corta a marca de fim.
    bytes[24..28].copy_from_slice(&(used - 8).to_le_bytes());
    let record = Record::parse(&mut bytes).unwrap();
    assert_eq!(record.attributes().filter(Result::is_err).count(), 1);
}

#[test]
fn a_negative_size_is_an_error() {
    for (allocated, logical) in [(u64::MAX, 0), (0, u64::MAX)] {
        let sizes = Sizes {
            allocated,
            logical,
            ..Sizes::default()
        };
        let mut bytes = RecordBuilder::new(1024)
            .non_resident(0x80, "", 0, sizes, &[0])
            .build();
        let record = Record::parse(&mut bytes).unwrap();
        assert_eq!(FileParts::read(&record), Err(NtfsError::Attribute));
    }
}

/// Usa tudo que o crate oferece, sem conferir o resultado.
fn read_everything(bytes: &mut [u8]) {
    let Ok(record) = Record::parse(bytes) else {
        return;
    };
    _ = FileParts::read(&record).map(|parts| parts.facts());
    for name in record.names().flatten() {
        assert!(name.units().count() > 0);
    }
    for attribute in record.attributes().flatten() {
        if let Body::NonResident(extent) = attribute.body {
            assert!(runs(extent.runs).count() <= extent.runs.len() + 1);
        }
    }
}

#[test]
fn a_record_cut_anywhere_never_panics() {
    let bytes = complete().build();
    for len in 0..=bytes.len() {
        read_everything(&mut bytes[..len].to_vec());
        // Corta também só a parte que diz estar em uso.
        let mut shorter = bytes.clone();
        shorter[24..28].copy_from_slice(&(len as u32).to_le_bytes());
        read_everything(&mut shorter);
    }
}

proptest! {
    #[test]
    fn damaged_records_never_panic(
        damage in vec((any::<prop::sample::Index>(), any::<u8>()), 1..8),
    ) {
        let mut bytes = complete().build();
        for (at, value) in damage {
            // Preserva as marcas de setor, para o estrago chegar aos atributos.
            let at = at.index(bytes.len());
            if at % 512 < 510 && !(48..54).contains(&at) {
                bytes[at] = value;
            }
        }
        read_everything(&mut bytes);
    }

    #[test]
    fn names_come_back_as_written(
        names in vec((any::<u64>(), vec(any::<u16>(), 1..=60), 0..4u8), 0..6),
        large in any::<bool>(),
    ) {
        let mut builder = RecordBuilder::new(if large { 4096 } else { 2048 });
        for (parent, name, space) in &names {
            builder = builder.file_name(*parent, name, *space);
        }
        let mut bytes = builder.build();
        let record = Record::parse(&mut bytes).unwrap();
        let read: Vec<_> = record
            .names()
            .map(Result::unwrap)
            .map(|name| (name.parent, name.units().collect::<Vec<_>>()))
            .collect();
        let expected: Vec<_> = names
            .into_iter()
            .filter(|(.., space)| *space != 2)
            .map(|(parent, name, _)| (FileRef::from_raw(parent), name))
            .collect();
        prop_assert_eq!(read, expected);
    }
}
