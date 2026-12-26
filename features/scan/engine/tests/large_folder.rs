//! Mede a leitura comum em uma pasta grande: o custo de mostrar o que já foi
//! encontrado e o tempo para cancelar.
//!
//! `HECTARE_LARGE_FOLDER` aponta para uma pasta com muitos itens:
//!
//! `cargo test --release -p hectare-scan --test large_folder -- --ignored --nocapture`

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "são testes")]

use hectare_core::ItemPath;
use hectare_scan::{Control, Engine, Options, scan};
use std::{
    env,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

const TURNS: usize = 11;

fn large_folder() -> PathBuf {
    let folder = env::var_os("HECTARE_LARGE_FOLDER");
    folder.expect("falta escolher a pasta").into()
}

fn time(root: &Path, folders: &[ItemPath]) -> Duration {
    let control = Control::new();
    if !folders.is_empty() {
        control.follow(folders.to_vec());
    }
    let options = Options {
        engine: Engine::Folders,
        ..Options::default()
    };
    let start = Instant::now();
    scan(root, &options, &control).unwrap();
    start.elapsed()
}

#[test]
#[ignore = "mede tempo em uma pasta grande"]
fn following_costs_at_most_five_percent() {
    let root = &large_folder();
    let first = scan(root, &Options::default(), &Control::new()).unwrap();
    // A pasta aberta e todas as que estão logo abaixo dela.
    let mut folders = vec![ItemPath::root()];
    let below = first.tree.children(first.tree.root().id());
    folders.extend(below.map(|entry| ItemPath::root().child(entry.name())));

    // Uma de cada por vez, para que o resto do computador pese igual nas duas.
    let (mut plain, mut followed) = (Vec::new(), Vec::new());
    for _ in 0..TURNS {
        plain.push(time(root, &[]));
        followed.push(time(root, &folders));
    }
    plain.sort_unstable();
    followed.sort_unstable();
    let (plain, followed) = (plain[TURNS / 2], followed[TURNS / 2]);
    let cost = (followed.as_secs_f64() / plain.as_secs_f64() - 1.) * 100.;
    println!("sem mostrar {plain:?}, mostrando {followed:?}, {cost:.1}%");
    assert!(cost <= 5., "{cost:.1}%");
}

#[test]
#[ignore = "mede tempo em uma pasta grande"]
fn cancelling_waits_only_for_the_disk() {
    let root = &large_folder();
    let options = Options {
        engine: Engine::Folders,
        ..Options::default()
    };
    // Da espera menor para a maior, cada leitura passa por pastas que ainda não
    // estão na memória do sistema.
    for wait in [10, 30, 100, 300, 600, 1000, 2000, 3000, 5000] {
        let control = Control::new();
        control.follow(vec![ItemPath::root()]);
        let (scan, late) = thread::scope(|scope| {
            let scanning = scope.spawn(|| scan(root, &options, &control).unwrap());
            thread::sleep(Duration::from_millis(wait));
            let start = Instant::now();
            control.cancel();
            (scanning.join().unwrap(), start.elapsed())
        });
        let items = scan.tree.root().file_count() + scan.tree.root().dir_count();
        println!("em {wait} ms, com {items} itens: parou em {late:?}");
        if scan.cancelled {
            // Um pedido que o disco já recebeu não pode ser desfeito. A janela
            // responde antes disso, sem esperar.
            assert!(late <= Duration::from_secs(2), "{late:?}");
        }
    }
}
