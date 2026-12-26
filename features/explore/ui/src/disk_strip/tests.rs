use super::{Parts, share};
use hectare_core::ByteSize;
use hectare_session::DiskSpace;

fn parts(files: u64, total: u64, free: u64) -> [u64; 3] {
    let disk = DiskSpace {
        total: ByteSize::new(total),
        free: ByteSize::new(free),
    };
    let parts = Parts::new(ByteSize::new(files), disk);
    [parts.files, parts.unknown, parts.free].map(ByteSize::bytes)
}

#[test]
fn the_parts_add_up_to_the_disk() {
    assert_eq!(parts(352, 500, 140), [352, 8, 140]);
    assert_eq!(parts(0, 500, 500), [0, 0, 500]);
    assert_eq!(parts(500, 500, 0), [500, 0, 0]);
}

#[test]
fn what_is_unknown_is_never_negative() {
    assert_eq!(parts(400, 500, 140), [400, 0, 140]);
    // Um sistema pode informar mais espaço livre do que o total.
    assert_eq!(parts(10, 500, 600), [10, 0, 600]);
}

#[test]
fn an_empty_part_is_not_drawn() {
    assert_eq!(share(ByteSize::ZERO, 10.), None);
    assert_eq!(share(ByteSize::new(5), 10.), Some(0.5));
}
