//! Um disco inventado, sempre igual.

use hectare_core::{Timestamp, Tree};
use hectare_testkit::{
    generator::Random,
    nested::{self, Nested, dir},
};

const DAY: u32 = 86_400;
const NOW: u32 = 20_000 * DAY;
const GB: u64 = 1 << 30;

/// Data usada como "hoje".
pub fn now() -> Timestamp {
    Timestamp::from_unix(i64::from(NOW)).unwrap()
}

/// Cria `count` arquivos que somam cerca de `total` GB, com até `days` dias.
fn files(name: &str, extension: &str, total: u64, count: u64, days: u32) -> Vec<Nested> {
    let mut random = Random::new(total * 1_000 + count);
    let weights: Vec<u64> = (0..count)
        .map(|_| {
            let value = random.next() % 1_000;
            40 + value * value / 1_000
        })
        .collect();
    let sum: u64 = weights.iter().sum();
    let mut index = 0;
    weights
        .into_iter()
        .map(|weight| {
            index += 1;
            let age = days / 3 + (random.next() % u64::from(days)) as u32;
            Nested::File {
                name: format!("{name} {index:02}.{extension}"),
                size: total * GB / sum * weight,
                modified: NOW - age * DAY,
            }
        })
        .collect()
}

fn folder(name: &str, parts: impl IntoIterator<Item = Vec<Nested>>) -> Nested {
    dir(name, parts.into_iter().flatten().collect())
}

pub fn tree() -> Tree {
    let users = folder(
        "Usuários",
        [vec![
            folder(
                "Vídeos",
                [
                    vec![folder("Viagens", [files("Praia", "mp4", 46, 14, 1_400)])],
                    vec![folder("Gravações", [files("Aula", "mkv", 38, 30, 300)])],
                    files("Clipe", "mp4", 9, 12, 700),
                ],
            ),
            folder(
                "Fotos",
                [vec![
                    folder("2023", [files("Foto", "jpg", 14, 160, 1_500)]),
                    folder("2024", [files("Foto", "jpg", 19, 220, 900)]),
                    folder("2025", [files("Foto", "jpg", 11, 120, 200)]),
                ]],
            ),
            folder(
                "Música",
                [
                    vec![folder("Álbuns", [files("Faixa", "flac", 17, 120, 3_000)])],
                    files("Mixagem", "wav", 4, 8, 900),
                ],
            ),
            folder(
                "Downloads",
                [
                    files("Pacote", "zip", 21, 24, 800),
                    files("Instalador", "exe", 8, 18, 1_000),
                    files("Manual", "pdf", 3, 40, 1_200),
                ],
            ),
            folder(
                "Documentos",
                [
                    files("Relatório", "docx", 9, 80, 800),
                    vec![folder(
                        "Digitalizados",
                        [files("Página", "pdf", 7, 60, 2_500)],
                    )],
                ],
            ),
        ]],
    );
    let games = folder(
        "Jogos",
        [vec![
            folder(
                "Corrida",
                [
                    files("Pista", "pak", 34, 26, 250),
                    files("Jogo", "dll", 5, 20, 250),
                ],
            ),
            folder(
                "Aventura",
                [
                    files("Mapa", "pak", 27, 40, 600),
                    files("Trilha", "ogg", 4, 30, 600),
                    files("Cena", "webm", 8, 9, 600),
                ],
            ),
        ]],
    );
    let programs = folder(
        "Programas",
        [vec![
            folder("Editor", [files("Módulo", "dll", 7, 90, 200)]),
            folder(
                "Navegador",
                [
                    files("Biblioteca", "dll", 5, 60, 30),
                    // Muitos arquivos minúsculos: viram "itens menores".
                    files("Cache", "tmp", 1, 4_000, 20),
                ],
            ),
        ]],
    );
    let projects = folder(
        "Projetos",
        [vec![
            folder(
                "Aplicativo",
                [
                    files("fonte", "rs", 5, 150, 60),
                    vec![folder("Compilação", [files("saída", "o", 16, 120, 20)])],
                ],
            ),
            folder(
                "Site",
                [
                    files("página", "js", 3, 100, 400),
                    files("capa", "png", 4, 40, 400),
                ],
            ),
        ]],
    );
    let system = folder(
        "Sistema",
        [
            files("Sistema", "dll", 19, 220, 500),
            files("Dados", "dat", 8, 90, 500),
        ],
    );
    nested::tree(&[users, games, programs, projects, system]).unwrap()
}
