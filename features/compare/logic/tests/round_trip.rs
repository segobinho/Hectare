//! O que foi salvo volta igual, e um arquivo com defeito nunca vira leitura.

#![allow(
    clippy::unwrap_used,
    reason = "o Clippy só reconhece como teste as funções com `#[test]`"
)]

mod common;

use common::{build, details, everything, open, saved};
use hectare_core::{Batch, ByteSize, Item, Tree, TreeBuilder};
use hectare_snapshot::{Info, ReadError, read, read_info, write};
use hectare_testkit::generator::model;
use proptest::prelude::*;
use std::sync::atomic::AtomicBool;

proptest! {
    #[test]
    fn a_tree_comes_back_equal(model in model(60)) {
        let tree = build(b"C:\\", &model);
        let file = saved(&tree);
        let (info, opened) = open(&file).unwrap();
        prop_assert_eq!(everything(&opened), everything(&tree));
        prop_assert_eq!(&info, &Info::of(&tree, details()));
        prop_assert_eq!(read_info(&mut &file[..]).unwrap(), info);
        // Salvar o que foi aberto dá o mesmo arquivo.
        prop_assert_eq!(saved(&opened), file);
    }

    #[test]
    fn a_changed_byte_is_noticed(model in model(30), at: prop::sample::Index, flip in 1..=255_u8) {
        let mut file = saved(&build(b"/", &model));
        let at = at.index(file.len());
        file[at] ^= flip;
        prop_assert!(open(&file).is_err(), "byte {at}");
    }
}

/// Uma pasta com `count` arquivos de nomes parecidos.
fn wide(count: usize) -> Tree {
    let mut builder = TreeBuilder::new(b"D:\\").unwrap();
    let mut batch = Batch::new(builder.root_dir());
    for index in 0..count {
        let size = ByteSize::new(index as u64 * 4096);
        let name = format!("arquivo-{index}");
        batch.push(name.as_bytes(), Item::file(size, size)).unwrap();
    }
    builder.add(&batch).unwrap();
    builder.finish().unwrap()
}

#[test]
fn a_file_cut_anywhere_is_refused() {
    let file = saved(&wide(40));
    for end in 0..file.len() {
        let error = open(&file[..end]).unwrap_err();
        let expected = if end < 8 {
            matches!(error, ReadError::NotASnapshot)
        } else {
            matches!(error, ReadError::Damaged)
        };
        assert!(expected, "cortado em {end}: {error:?}");
    }
    let mut longer = file;
    longer.push(0);
    assert!(matches!(open(&longer), Err(ReadError::Damaged)));
}

#[test]
fn a_folder_can_span_many_blocks() {
    let tree = wide(150_000);
    let (_, opened) = open(&saved(&tree)).unwrap();
    assert_eq!(opened.root().disk(), tree.root().disk());
    let names = |tree: &Tree| {
        let children = tree.children(tree.root().id());
        children
            .map(|child| child.name().to_vec())
            .collect::<Vec<_>>()
    };
    assert!(names(&opened) == names(&tree));
}

/// Pastas com o mesmo nome, uma dentro da outra.
fn deep(levels: u32) -> Tree {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let mut dir = builder.root_dir();
    for _ in 0..levels {
        let inner = builder.dir_ids().next().unwrap();
        let mut batch = Batch::new(dir);
        batch.push(b"a", Item::dir(inner)).unwrap();
        builder.add(&batch).unwrap();
        dir = inner;
    }
    builder.add(&Batch::new(dir)).unwrap();
    builder.finish().unwrap()
}

#[test]
fn a_very_deep_tree_comes_back() {
    let file = saved(&deep(10_000));
    // Tão repetido que encolheria demais, e por isso foi guardado sem compactar.
    assert!(file.len() > 10_000);
    let (info, _) = open(&file).unwrap();
    assert_eq!(info.dirs, 10_000);
}

#[test]
fn an_impossible_depth_is_refused() {
    let error = write(&deep(32_769), details(), &mut Vec::new()).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
}

#[test]
fn long_names_come_back() {
    let mut builder = TreeBuilder::new(&vec![b'r'; 1 << 20]).unwrap();
    let mut batch = Batch::new(builder.root_dir());
    for letter in b"abcdef" {
        let name = vec![*letter; (2 << 20) - 1];
        batch.push(&name, Item::other()).unwrap();
    }
    builder.add(&batch).unwrap();
    let tree = builder.finish().unwrap();
    let (_, opened) = open(&saved(&tree)).unwrap();
    assert!(everything(&opened) == everything(&tree));
}

/// Um resumo intacto na frente do conteúdo de outra leitura.
#[test]
fn a_summary_from_another_reading_is_refused() {
    let one_file = |bytes| {
        let mut builder = TreeBuilder::new(b"/").unwrap();
        let mut root = Batch::new(builder.root_dir());
        let size = ByteSize::new(bytes);
        root.push(b"um", Item::file(size, size)).unwrap();
        builder.add(&root).unwrap();
        saved(&builder.finish().unwrap())
    };
    let (small, large) = (one_file(10), one_file(20));
    // Oito bytes de assinatura, dois de versão, e o tamanho e a soma do resumo.
    let end = |file: &[u8]| {
        let size = u32::from_le_bytes(file[10..14].try_into().unwrap());
        18 + size as usize
    };
    let mixed = [&small[..end(&small)], &large[end(&large)..]].concat();
    assert!(open(&small).is_ok() && open(&large).is_ok());
    assert!(matches!(open(&mixed), Err(ReadError::Damaged)));
}

#[test]
fn a_newer_version_is_named() {
    let mut file = saved(&wide(1));
    file[8] = 2;
    assert!(matches!(open(&file), Err(ReadError::Newer)));
    assert!(matches!(read_info(&mut &file[..]), Err(ReadError::Newer)));
}

#[test]
fn another_kind_of_file_is_refused() {
    for file in [
        &b""[..],
        b"HCTR",
        b"%PDF-1.7 qualquer coisa",
        b"HCTR\n\x1A\n\0\0\0\0\0",
    ] {
        assert!(matches!(open(file), Err(ReadError::NotASnapshot)));
    }
}

#[test]
fn opening_can_be_cancelled() {
    let file = saved(&wide(10));
    let result = read(&mut &file[..], &AtomicBool::new(true));
    assert!(matches!(result, Err(ReadError::Cancelled)));
}

/// Troca o conteúdo do primeiro bloco e refaz a conferência dele.
fn with_block(raw: &[u8]) -> Vec<u8> {
    let file = saved(&wide(3));
    let header = u32::from_le_bytes(file[10..14].try_into().unwrap()) as usize;
    let mut file = file[..18 + header].to_vec();
    let size = (raw.len() as u32).to_le_bytes();
    file.extend_from_slice(&size);
    file.extend_from_slice(&size);
    file.extend_from_slice(&crc32fast::hash(raw).to_le_bytes());
    file.extend_from_slice(raw);
    file.extend_from_slice(&[0; 12]);
    file
}

#[test]
fn a_small_file_cannot_claim_a_huge_tree() {
    // Bilhões de itens prometidos, sem nenhum dentro.
    let many = [0xFF, 0xFF, 0xFF, 0xFF, 0x0F, 0, 0, 0, 0, 0, 0, 0, 0];
    // Um nome de 2 GB.
    let long = [
        1, 1, 5, 0, 1, 1, 1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 7, 0, 0, 0,
    ];
    for raw in [&many[..], &long, b"", &[0; 9], b"\x01"] {
        assert!(
            matches!(open(&with_block(raw)), Err(ReadError::Damaged)),
            "{raw:?}"
        );
    }
}

#[test]
fn a_block_cannot_grow_too_much() {
    let mut file = with_block(&[]);
    let start = file.len() - 24;
    for (size, packed) in [(u32::MAX, u32::MAX), (8 << 20, 10), (65, 1), (1, 2)] {
        file[start..start + 4].copy_from_slice(&size.to_le_bytes());
        file[start + 4..start + 8].copy_from_slice(&packed.to_le_bytes());
        file[start + 8] = 1;
        assert!(
            matches!(open(&file), Err(ReadError::Damaged)),
            "{size} {packed}"
        );
    }
}
