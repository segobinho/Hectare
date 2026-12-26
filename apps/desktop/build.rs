//! Coloca o ícone no programa do Windows.

fn main() {
    // Nos outros sistemas não faz nada.
    let result = embed_resource::compile("assets/hectare.rc", embed_resource::NONE);
    if let Err(error) = result.manifest_optional() {
        // Sem o ícone, o programa funciona igual.
        println!("cargo::warning=o ícone não foi incluído: {error}");
    }
}
