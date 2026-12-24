use super::{Dependency, Package, check, parse_metadata};
use serde_json::json;

fn package(name: &str, dir: &str, dependencies: &[&str]) -> Package {
    let dependencies = dependencies
        .iter()
        .map(|&name| Dependency {
            name: name.into(),
            only_in_tests: false,
        })
        .collect();
    Package {
        name: name.into(),
        dir: dir.into(),
        dependencies,
    }
}

/// Projeto pequeno com um crate de cada tipo. `changed` entra no lugar do
/// crate de mesmo nome, ou é acrescentado se o nome for novo.
fn problems_with(changed: Package) -> Vec<String> {
    let mut packages = vec![
        package("core", "shared/core", &[]),
        package("testkit", "shared/testkit", &["serde_json"]),
        package("design", "shared/design", &["gpui"]),
        package("ops", "features/cleanup/logic", &["core"]),
        package(
            "ops-ui",
            "features/cleanup/ui",
            &["ops", "core", "design", "gpui-kit"],
        ),
        package("viz", "features/explore/layout", &["core"]),
        package("app", "apps/desktop", &["ops-ui", "viz", "design", "gpui"]),
        package("cli", "apps/cli", &["ops", "core"]),
    ];
    packages.retain(|package| package.name != changed.name);
    packages.push(changed);
    check(&packages)
}

#[test]
fn accepts_the_documented_structure() {
    assert_eq!(problems_with(package("core", "shared/core", &[])), [""; 0]);
}

#[test]
fn accepts_logic_split_in_the_same_slice() {
    let engine = package("scan", "features/cleanup/engine", &["ops"]);
    assert_eq!(problems_with(engine), [""; 0]);
}

#[test]
fn rejects_forbidden_dependencies() {
    let cases = [
        // Uma fatia não depende de outra.
        ("viz", "features/explore/layout", "ops"),
        ("ops-ui", "features/cleanup/ui", "viz"),
        // Quem não usa o GPUI também não o recebe por outro crate.
        ("core", "shared/core", "design"),
        ("cli", "apps/cli", "ops-ui"),
        // A lógica não conhece telas, GPUI nem o visual comum.
        ("ops", "features/cleanup/logic", "ops-ui"),
        ("ops", "features/cleanup/logic", "gpui"),
        ("ops", "features/cleanup/logic", "design"),
        // `shared` não depende de fatias, e só parte dele usa o GPUI.
        ("core", "shared/core", "ops"),
        ("core", "shared/core", "gpui-kit"),
        // O terminal não carrega a interface.
        ("cli", "apps/cli", "gpui"),
        // Ninguém depende de um aplicativo.
        ("core", "shared/core", "app"),
        ("cli", "apps/cli", "app"),
    ];
    for (name, dir, dependency) in cases {
        let expected = format!("{name} não pode depender de {dependency}");
        assert_eq!(problems_with(package(name, dir, &[dependency])), [expected]);
    }
}

#[test]
fn allows_testkit_only_in_tests() {
    let mut core = package("core", "shared/core", &["testkit"]);
    core.dependencies[0].only_in_tests = true;
    assert_eq!(problems_with(core), [""; 0]);

    let core = package("core", "shared/core", &["testkit"]);
    assert_eq!(problems_with(core), ["core não pode depender de testkit"]);
}

#[test]
fn rejects_unknown_folders() {
    let stray = package("stray", "utils", &[]);
    assert_eq!(
        problems_with(stray),
        ["stray está em uma pasta fora do padrão: utils"]
    );
}

#[test]
fn reads_only_what_the_rules_need() {
    let root = std::env::temp_dir();
    let metadata = json!({
        "workspace_root": root,
        "packages": [{
            "name": "core",
            "manifest_path": root.join("shared").join("core").join("Cargo.toml"),
            "dependencies": [{ "name": "a", "kind": null }, { "name": "b", "kind": "dev" }],
        }],
    });
    let packages = parse_metadata(&metadata).unwrap();
    assert_eq!(packages.len(), 1);
    assert_eq!(packages[0].name, "core");
    let tests_only: Vec<_> = packages[0]
        .dependencies
        .iter()
        .map(|d| (d.name.as_str(), d.only_in_tests))
        .collect();
    assert_eq!(tests_only, [("a", false), ("b", true)]);
}

#[test]
fn unexpected_metadata_is_an_error() {
    assert!(parse_metadata(&json!({})).is_none());
}
