//! Um primeiro setor qualquer é recusado ou descreve um volume possível.
#![no_main]

use hectare_ntfs::Boot;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut sector = data.to_vec();
    if let Some(name) = sector.get_mut(3..11) {
        name.copy_from_slice(b"NTFS    ");
    }
    if let Ok(boot) = Boot::parse(&sector) {
        assert!(boot.cluster_size.is_power_of_two());
        assert!(boot.sector_size <= boot.cluster_size);
        assert!((1024..=4096).contains(&boot.record_size));
        assert!((1..boot.volume_size).contains(&boot.mft_offset));
    }
});
