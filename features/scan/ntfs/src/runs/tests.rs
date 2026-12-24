use super::{Run, runs};
use crate::NtfsError;
use hectare_testkit::ntfs;
use proptest::{collection::vec, option, prelude::*};

fn read(bytes: &[u8]) -> Vec<Result<(Option<u64>, u64), NtfsError>> {
    runs(bytes)
        .map(|run| run.map(|Run { start, clusters }| (start, clusters)))
        .collect()
}

/// Exemplo da documentação do projeto Linux-NTFS, com um buraco no meio e um
/// trecho que volta para trás.
#[test]
fn reads_known_bytes() {
    let bytes = [
        0x21, 0x18, 0x34, 0x56, // 24 clusters em 0x5634
        0x01, 0x05, // buraco de 5
        0x11, 0x10, 0xF0, // 16 clusters, 16 antes do primeiro trecho
        0x00, 0xFF,
    ];
    let expected = [
        Ok((Some(0x5634), 0x18)),
        Ok((None, 5)),
        Ok((Some(0x5624), 0x10)),
    ];
    assert_eq!(read(&bytes), expected);
    assert_eq!(read(&[0]), []);
}

#[test]
fn refuses_impossible_lists() {
    let max = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x7F];
    let after = |header: u8, parts: &[&[u8]]| [&[header][..], &parts.concat()].concat();
    let cases = [
        // Sem fim, cortada e com o comprimento ausente, zero ou negativo.
        vec![],
        vec![0x21, 0x18, 0x34],
        vec![0x10, 0x05, 0],
        vec![0x11, 0x00, 0x05, 0],
        vec![0x11, 0x80, 0x05, 0],
        // Posição negativa.
        vec![0x11, 0x01, 0x80, 0],
        // Números com mais de 8 bytes.
        after(0x19, &[&[1; 9], &[1], &[0]]),
        after(0x91, &[&[1], &[1; 9], &[0]]),
        // O fim do trecho não cabe.
        after(0x81, &[&[1], &max, &[0]]),
        // Um buraco também precisa de comprimento.
        vec![0x01, 0x00, 0],
    ];
    for bytes in cases {
        assert_eq!(read(&bytes), [Err(NtfsError::Runs)], "{bytes:x?}");
    }
    // A soma das distâncias não cabe.
    let bytes = [after(0x81, &[&[1], &[0xFE], &max[1..]]), vec![0x11, 1, 2]].concat();
    assert_eq!(read(&bytes)[1..], [Err(NtfsError::Runs)]);
}

proptest! {
    #[test]
    fn lists_come_back_as_written(
        list in vec((option::of(0..1u64 << 60), 1..1u64 << 60), 0..20),
    ) {
        let read: Vec<_> = read(&ntfs::runs(&list)).into_iter().map(Result::unwrap).collect();
        prop_assert_eq!(read, list);
    }

    #[test]
    fn any_bytes_end_without_panic(bytes in vec(any::<u8>(), 0..64)) {
        prop_assert!(runs(&bytes).count() <= bytes.len() + 1);
    }
}
