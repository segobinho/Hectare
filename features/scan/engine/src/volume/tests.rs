#[test]
#[cfg(any(windows, target_os = "linux"))]
fn lists_the_volume_of_this_project() {
    let here = std::path::absolute(env!("CARGO_MANIFEST_DIR")).unwrap();
    let volumes = super::volumes().unwrap();
    let volume = volumes
        .iter()
        .filter(|volume| here.starts_with(&volume.root))
        .max_by_key(|volume| volume.root.as_os_str().len())
        .unwrap();
    assert!(volume.total > volume.free, "{volume:?}");
    assert!(!volume.file_system.is_empty());
}
