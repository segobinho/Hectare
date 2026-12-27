use super::Disks;
use hectare_core::ByteSize;
use hectare_scan::{Media, Volume};
use hectare_session::DiskSpace;
use std::path::Path;

#[test]
fn only_the_start_of_a_disk_has_its_space() {
    let [total, free] = [500, 140].map(ByteSize::new);
    let disks = Disks::Ready(vec![Volume {
        root: "/dados".into(),
        label: None,
        file_system: "ext4".into(),
        id: None,
        total,
        free,
        media: Media::Unknown,
    }]);
    let space = Some(DiskSpace { total, free });
    assert_eq!(disks.space(Path::new("/dados")), space);
    assert_eq!(disks.space(Path::new("/dados/fotos")), None);
    assert_eq!(disks.used(Path::new("/dados")), Some(ByteSize::new(360)));
    assert_eq!(Disks::Loading.space(Path::new("/dados")), None);
}
