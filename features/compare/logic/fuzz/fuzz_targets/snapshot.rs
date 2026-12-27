//! Um arquivo qualquer é recusado ou vira uma leitura que pode ser salva,
//! aberta de novo e comparada.
#![no_main]

use hectare_snapshot::{Case, Comparison, read, write};
use libfuzzer_sys::fuzz_target;
use std::sync::{Arc, atomic::AtomicBool};

fuzz_target!(|data: &[u8]| {
    let cancel = AtomicBool::new(false);
    let Ok((info, tree)) = read(&mut &data[..], &cancel) else {
        return;
    };
    let mut saved = Vec::new();
    write(&tree, info.details, &mut saved).expect("a gravação na memória não falha");
    let (again, copy) = read(&mut &saved[..], &cancel).expect("o que foi salvo abre");
    assert_eq!(again, info);
    let (tree, copy) = (Arc::new(tree), Arc::new(copy));
    for case in [Case::Matters, Case::Ignored] {
        let compared = Comparison::new(Arc::clone(&tree), Arc::clone(&copy), case, &cancel);
        let compared = compared.expect("ninguém cancelou");
        assert!(compared.files().is_empty());
        assert_eq!(compared.root().difference, 0);
    }
});
