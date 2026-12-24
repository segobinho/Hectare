use super::{choose, parse};
use std::path::Path;

const LIST: &[u8] = b"\
22 1 8:2 / / rw,relatime shared:1 - ext4 /dev/sda2 rw
23 22 0:21 / /proc rw - proc proc rw
24 22 0:22 / /run rw shared:2 master:3 - tmpfs tmpfs rw
25 22 8:17 / /media/meu\\040disco rw - ext4 /dev/sdb1 rw
26 22 8:2 /home /mnt/outra rw - ext4 /dev/sda2 rw
27 22 0:40 / /srv/a rw - btrfs /dev/sdc1 rw
28 22 0:41 / /srv rw - btrfs /dev/sdc1 rw
29 22 0:50 / /var/lib/docker/x rw - overlay overlay rw
linha sem sentido
";

#[test]
fn reads_the_list_of_mounts() {
    let mounts = parse(LIST);
    assert_eq!(mounts.len(), 8);
    assert_eq!(mounts[0].device, "8:2");
    assert_eq!(mounts[2].file_system, "tmpfs");
    assert_eq!(mounts[3].root, Path::new("/media/meu disco"));
    assert_eq!(mounts[3].source, Path::new("/dev/sdb1"));
}

#[test]
fn each_disk_appears_once_in_the_shortest_path() {
    let roots: Vec<_> = choose(parse(LIST))
        .into_iter()
        .map(|mount| mount.root)
        .collect();
    let expected = ["/", "/proc", "/media/meu disco", "/srv"];
    assert_eq!(roots, expected.map(Path::new));
}
