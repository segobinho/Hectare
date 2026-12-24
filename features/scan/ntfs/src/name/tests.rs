use super::FileName;
use crate::{Attribute, Body, Extent, Kind, NtfsError};
use hectare_testkit::ntfs::file_name;

#[test]
fn accepts_the_longest_name_and_half_pairs() {
    let mut units = vec![u16::from(b'n'); 254];
    units.push(0xD83E);
    let value = file_name(5, &units, 0, None);
    let name = FileName::from_value(&value).unwrap();
    assert_eq!(name.units().collect::<Vec<_>>(), units);
    assert_eq!(name.reparse_tag, None);
}

#[test]
fn refuses_an_empty_or_cut_name() {
    assert_eq!(FileName::from_value(&file_name(5, &[], 1, None)), None);
    let value = file_name(5, &[65, 66], 1, None);
    for len in 0..value.len() {
        assert_eq!(FileName::from_value(&value[..len]), None, "{len} bytes");
    }
}

#[test]
fn a_name_is_never_outside_the_record() {
    let attribute = Attribute {
        kind: Kind::FILE_NAME,
        name: &[],
        body: Body::NonResident(Extent {
            first_cluster: 0,
            size: None,
            initialized: 0,
            runs: &[0],
        }),
    };
    assert_eq!(FileName::parse(&attribute), Err(NtfsError::Attribute));
}
