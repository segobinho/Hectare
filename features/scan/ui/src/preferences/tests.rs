use super::{RECENTS, ReadingPreferences};
use hectare_core::ByteSize;
use std::path::{Path, PathBuf};

#[test]
fn survives_being_written_and_read() {
    let mut preferences = ReadingPreferences {
        fast_read: false,
        follow: false,
        ignored: vec![PathBuf::from("/dados/cópias")],
        recent: Vec::new(),
    };
    preferences.remember(Path::new("/dados"), ByteSize::new(7));
    let text = serde_json::to_string(&preferences).unwrap();
    assert_eq!(
        serde_json::from_str::<ReadingPreferences>(&text).unwrap(),
        preferences
    );
}

#[test]
fn an_empty_file_means_the_default_choices() {
    let preferences: ReadingPreferences = serde_json::from_str("{}").unwrap();
    assert_eq!(preferences, ReadingPreferences::default());
    assert!(preferences.fast_read);
}

#[test]
fn remembers_only_the_latest_places_without_repeating() {
    let mut preferences = ReadingPreferences::default();
    for name in 0..RECENTS + 2 {
        preferences.remember(Path::new(&format!("/{name}")), ByteSize::new(1));
    }
    preferences.remember(Path::new("/4"), ByteSize::new(9));
    let names: Vec<_> = preferences
        .recent
        .iter()
        .map(|recent| recent.path.to_str().unwrap())
        .collect();
    assert_eq!(names, ["/4", "/6", "/5", "/3", "/2"]);
    assert_eq!(preferences.last_read(Path::new("/4")).unwrap().disk, 9);
}
