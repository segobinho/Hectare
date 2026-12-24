use super::restore;
use crate::NtfsError;
use hectare_testkit::ntfs::RecordBuilder;

fn record() -> Vec<u8> {
    // O valor passa por cima da primeira marca.
    RecordBuilder::new(1024)
        .resident(0x100, "", &[7; 700])
        .build()
}

#[test]
fn puts_the_original_bytes_back() {
    let mut bytes = record();
    assert_ne!(bytes[510..512], [7, 7]);
    restore(&mut bytes).unwrap();
    assert_eq!(bytes[510..512], [7, 7]);
    assert_eq!(bytes[1022..1024], [0, 0]);
}

#[test]
fn a_different_mark_means_an_interrupted_write() {
    for at in [510, 511, 1022, 1023] {
        let mut bytes = record();
        bytes[at] ^= 1;
        assert_eq!(restore(&mut bytes), Err(NtfsError::TornRecord), "{at}");
    }
}

#[test]
fn refuses_a_list_of_the_wrong_size_or_place() {
    for (at, value) in [(6, 2), (6, 4), (6, 0), (4, 506), (4, u16::MAX)] {
        let mut bytes = record();
        bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
        assert_eq!(restore(&mut bytes), Err(NtfsError::Header), "{at} {value}");
    }
    assert_eq!(restore(&mut record()[..1000]), Err(NtfsError::Header));
    assert_eq!(restore(&mut []), Err(NtfsError::Header));
}
