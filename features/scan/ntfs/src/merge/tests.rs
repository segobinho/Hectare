use super::{DIRECTORY, FileFacts, FileParts, WOF_TAG};
use crate::{NtfsError, Record};
use hectare_testkit::ntfs::{self, RecordBuilder, Sizes};

const RUNS: &[u8] = &[0x11, 2, 9, 0];

fn parts(builder: &RecordBuilder) -> FileParts {
    FileParts::read(&Record::parse(&mut builder.build()).unwrap()).unwrap()
}

fn facts(builder: &RecordBuilder) -> FileFacts {
    parts(builder).facts()
}

fn record() -> RecordBuilder {
    RecordBuilder::new(1024).information(130_000_000, 0x20)
}

fn sizes(allocated: u64, logical: u64, compressed: Option<u64>) -> Sizes {
    Sizes {
        allocated,
        logical,
        compressed,
        ..Sizes::default()
    }
}

#[test]
fn a_common_file() {
    let file = record().non_resident(0x80, "", 0, sizes(8192, 5000, None), RUNS);
    let expected = FileFacts {
        logical: 5000,
        disk: 8192,
        extra_streams: 0,
        modified: 130_000_000,
        attributes: 0x20,
        reparse_tag: None,
    };
    assert_eq!(facts(&file), expected);
}

#[test]
fn a_file_inside_the_record_counts_multiples_of_eight() {
    for (len, disk) in [(0, 0), (1, 8), (8, 8), (600, 600), (601, 608)] {
        let facts = facts(&record().resident(0x80, "", &vec![1; len]));
        assert_eq!((facts.logical, facts.disk), (len as u64, disk));
    }
}

#[test]
fn compressed_and_sparse_files_use_the_real_space() {
    let file = record().non_resident(0x80, "", 0, sizes(65536, 60000, Some(4096)), RUNS);
    let compressed = facts(&file);
    assert_eq!((compressed.logical, compressed.disk), (60000, 4096));
    let sparse = Sizes {
        sparse: true,
        ..sizes(1 << 30, 1 << 30, Some(8192))
    };
    let sparse = facts(&record().non_resident(0x80, "", 0, sparse, RUNS));
    assert_eq!((sparse.logical, sparse.disk), (1 << 30, 8192));
}

#[test]
fn extra_streams_are_apart() {
    let file = record()
        .resident(0x80, "", b"oi")
        .resident(0x80, "pequeno", b"x")
        .non_resident(0x80, "grande", 0, sizes(8192, 5000, None), RUNS);
    let facts = facts(&file);
    assert_eq!((facts.logical, facts.disk), (2, 8));
    assert_eq!(facts.extra_streams, 8 + 8192);
}

#[test]
fn a_file_compressed_by_windows_uses_the_other_stream() {
    let stream = "WofCompressedData";
    let file = record()
        .non_resident(0x80, "", 0, sizes(65536, 60000, Some(0)), &[0x01, 16, 0])
        .non_resident(0x80, stream, 0, sizes(4096, 3000, None), RUNS);
    let wof = facts(&file.clone().resident(0xC0, "", &WOF_TAG.to_le_bytes()));
    assert_eq!((wof.logical, wof.disk, wof.extra_streams), (60000, 4096, 0));
    // Sem o ponto de reanálise, é só um fluxo com esse nome.
    let common = facts(&file);
    assert_eq!((common.disk, common.extra_streams), (0, 4096));
}

#[test]
fn directories_and_reparse_points() {
    let link = 0xA000_000Cu32;
    let dir = record().dir().resident(0xC0, "", &link.to_le_bytes());
    let facts = facts(&dir);
    assert_eq!(facts.attributes, 0x20 | DIRECTORY);
    assert_eq!(facts.reparse_tag, Some(link));
}

#[test]
fn the_name_tells_the_reparse_tag_when_the_value_is_outside() {
    let name = ntfs::file_name(5, &[65], 1, Some(77));
    let file = record().resident(0x30, "", &name).non_resident(
        0xC0,
        "",
        0,
        sizes(16384, 9000, None),
        RUNS,
    );
    assert_eq!(facts(&file).reparse_tag, Some(77));
}

/// Um arquivo muito fragmentado, com o conteúdo descrito em três registros.
#[test]
fn records_join_in_any_order() {
    let size = sizes(1 << 20, 1_000_000, None);
    let records = [
        parts(&record().dir()),
        parts(&RecordBuilder::new(1024).non_resident(0x80, "", 0, size, RUNS)),
        // A continuação não repete o tamanho, mesmo que haja lixo no campo.
        parts(&RecordBuilder::new(1024).non_resident(0x80, "", 128, size, RUNS)),
    ];
    let mut all = Vec::new();
    for order in [[0, 1, 2], [2, 1, 0], [1, 0, 2]] {
        let mut total = FileParts::default();
        for index in order {
            total.join(&records[index]);
        }
        all.push(total.facts());
    }
    assert_eq!((all[0].logical, all[0].disk), (1_000_000, 1 << 20));
    assert_eq!(all[0].modified, 130_000_000);
    assert!(all.iter().all(|facts| *facts == all[0]));
}

#[test]
fn a_short_or_misplaced_value_is_an_error() {
    let records = [
        RecordBuilder::new(1024).resident(0x10, "", &[0; 35]),
        RecordBuilder::new(1024).non_resident(0x10, "", 0, sizes(0, 0, None), RUNS),
        RecordBuilder::new(1024).resident(0xC0, "", &[0; 3]),
        RecordBuilder::new(1024).resident(0x30, "", &[0; 66]),
    ];
    for builder in records {
        let mut bytes = builder.build();
        let record = Record::parse(&mut bytes).unwrap();
        assert_eq!(FileParts::read(&record), Err(NtfsError::Attribute));
    }
}
