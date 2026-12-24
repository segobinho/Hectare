//! Uma lista de trechos qualquer termina e só traz trechos possíveis.
#![no_main]

use hectare_ntfs::runs;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut count = 0;
    let mut failed = false;
    for run in runs(data) {
        assert!(!failed, "a lista continuou depois de um erro");
        count += 1;
        match run {
            Ok(run) => {
                assert!(run.clusters > 0);
                let start = run.start.unwrap_or(0);
                assert!(start.checked_add(run.clusters).is_some());
            }
            Err(_) => failed = true,
        }
    }
    assert!(count <= data.len() + 1);
});
