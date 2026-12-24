use super::Boot;
use crate::NtfsError;
use hectare_testkit::ntfs::boot_sector;

fn with(at: usize, value: &[u8]) -> Result<Boot, NtfsError> {
    let mut sector = boot_sector(8, -10);
    sector[at..at + value.len()].copy_from_slice(value);
    Boot::parse(&sector)
}

#[test]
fn reads_a_common_volume() {
    let boot = Boot::parse(&boot_sector(8, -10)).unwrap();
    let expected = Boot {
        sector_size: 512,
        cluster_size: 4096,
        record_size: 1024,
        volume_size: 512_000_000,
        mft_offset: 16384,
    };
    assert_eq!(boot, expected);
}

#[test]
fn reads_both_ways_of_writing_a_size() {
    // 244 é -12: 2^12 setores por cluster, ou 2 MB.
    let boot = Boot::parse(&boot_sector(244, -12)).unwrap();
    assert_eq!((boot.cluster_size, boot.record_size), (2 << 20, 4096));
    // 128 ainda é uma quantidade: clusters de 64 KB.
    let boot = Boot::parse(&boot_sector(128, -10)).unwrap();
    assert_eq!(boot.cluster_size, 64 << 10);
    // Um registro com 2 clusters de 1 KB.
    let boot = Boot::parse(&boot_sector(2, 2)).unwrap();
    assert_eq!((boot.cluster_size, boot.record_size), (1024, 2048));
}

#[test]
fn refuses_impossible_fields() {
    assert_eq!(with(3, b"EXFAT   "), Err(NtfsError::NotNtfs));
    let field = |at, value: &[u8]| match with(at, value) {
        Err(NtfsError::Boot(field)) => field,
        other => panic!("aceitou {value:?} em {at}: {other:?}"),
    };
    for size in [0u16, 256, 1000, 8192] {
        assert_eq!(field(11, &size.to_le_bytes()), "bytes por setor");
    }
    for sectors in [0, 3, 129, 243] {
        assert_eq!(field(13, &[sectors]), "setores por cluster");
    }
    for size in [0, 3, 0x80, (-9i8) as u8, (-13i8) as u8] {
        assert_eq!(field(64, &[size]), "tamanho do registro");
    }
    for size in [0, u64::MAX] {
        assert_eq!(field(40, &size.to_le_bytes()), "tamanho do volume");
    }
    // Zero é o próprio primeiro setor, e 125.000 já passa do fim.
    for cluster in [0, 125_000, u64::MAX] {
        assert_eq!(field(48, &cluster.to_le_bytes()), "posição da MFT");
    }
}

#[test]
fn a_short_sector_is_an_error() {
    let sector = boot_sector(8, -10);
    for len in 0..65 {
        assert!(Boot::parse(&sector[..len]).is_err(), "{len} bytes");
    }
}
