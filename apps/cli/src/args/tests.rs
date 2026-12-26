use super::{Args, size};
use clap::CommandFactory as _;

#[test]
fn the_options_are_consistent() {
    Args::command().debug_assert();
}

#[test]
fn sizes_accept_the_usual_ways_of_writing() {
    let bytes = |text| size(text).ok().map(hectare_core::ByteSize::bytes);
    assert_eq!(bytes("0"), Some(0));
    assert_eq!(bytes("500"), Some(500));
    assert_eq!(bytes("10kb"), Some(10 << 10));
    assert_eq!(bytes("1,5 GB"), Some(3 << 29));
    assert_eq!(bytes("1.5GB"), Some(3 << 29));
    assert_eq!(bytes("2TB"), Some(2 << 40));
    for wrong in [
        "", "GB", "-1GB", "1XB", "1 000", "1.2.3MB", "inf", "nan", "1e3",
    ] {
        assert_eq!(bytes(wrong), None, "{wrong}");
    }
}
