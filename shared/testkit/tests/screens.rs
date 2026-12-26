//! Aplica as regras das telas a este projeto.

use hectare_testkit::screens;
use std::{error::Error, path::Path};

#[test]
fn screens_follow_the_visual_guide() -> Result<(), Box<dyn Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let problems = screens::violations(&root)?;
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    Ok(())
}
