//! Mensagens quaisquer nunca causam pânico, e a árvore não cresce mais do que
//! os bytes recebidos.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| hectare_scan::fuzz_helper(data));
