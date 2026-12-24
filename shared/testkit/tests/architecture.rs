//! Confere se este projeto segue as regras de `docs/organizacao.md`.

use hectare_testkit::architecture::violations;
use std::path::Path;

#[test]
fn project_follows_the_folder_rules() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let problems = violations(&root).unwrap();
    assert!(problems.is_empty(), "{problems:#?}");
}
