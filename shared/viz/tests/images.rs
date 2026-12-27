//! Imagens de referência, com um disco inventado.
//!
//! O desenho serve para conferir o cálculo e para mostrar o resultado antes de
//! existir uma janela. Ele não é o visual do programa. Para refazer os arquivos
//! depois de uma mudança desejada, rode com `HECTARE_NOVAS_IMAGENS=1`.

#![allow(
    clippy::unwrap_used,
    reason = "o Clippy só reconhece como teste as funções com `#[test]`"
)]

mod disk;
mod svg;

use hectare_core::{Age, FileKind, Tree};
use hectare_viz::{
    Arc, Chart, ColorBy, Rect, SunburstOptions, Tile, Tone, TreemapOptions, sunburst, tones,
    treemap,
};
use std::{env, fs, path::Path};
use svg::{Palette, Rgb};

/// Compara o texto com o arquivo guardado.
fn check(name: &str, image: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/images")
        .join(name);
    if env::var_os("HECTARE_NOVAS_IMAGENS").is_some() {
        fs::write(&path, image).unwrap();
        return;
    }
    let saved = fs::read_to_string(&path).unwrap();
    let changed = saved.lines().zip(image.lines()).position(|(a, b)| a != b);
    assert_eq!(
        changed.map(|line| line + 1),
        None,
        "{name} mudou nesta linha"
    );
    assert_eq!(saved.lines().count(), image.lines().count(), "{name}");
}

fn draw_treemap(tree: &Tree) -> Chart<Tile> {
    let area = Rect::from_size(svg::WIDTH, 820.0);
    treemap(tree, tree.root().id(), area, &TreemapOptions::default()).unwrap()
}

fn draw_sunburst(tree: &Tree) -> Chart<Arc> {
    let options = SunburstOptions {
        hole: 74.0,
        ..SunburstOptions::default()
    };
    sunburst(tree, tree.root().id(), svg::WIDTH / 2.0, &options).unwrap()
}

fn kinds() -> Vec<(&'static str, Rgb)> {
    let names = [
        "Vídeo",
        "Imagens",
        "Áudio",
        "Documentos",
        "Compactados",
        "Programas",
        "Código",
        "Outros",
    ];
    let tones = FileKind::ALL.map(Tone::Kind);
    legend(names.into_iter().zip(tones))
}

fn legend(tones: impl IntoIterator<Item = (&'static str, Tone)>) -> Vec<(&'static str, Rgb)> {
    tones
        .into_iter()
        .chain([("Itens menores", Tone::Smaller)])
        .map(|(name, tone)| (name, Palette::DARK.color(tone)))
        .collect()
}

fn colors<S>(tree: &Tree, chart: &Chart<S>, by: ColorBy) -> Vec<Rgb> {
    let tones = tones(tree, chart, by);
    tones
        .into_iter()
        .map(|tone| Palette::DARK.color(tone))
        .collect()
}

#[test]
fn treemap_by_kind() {
    let tree = disk::tree();
    let chart = draw_treemap(&tree);
    let colors = colors(&tree, &chart, ColorBy::Kind);
    let image = svg::treemap(
        "Treemap por tipo de arquivo",
        &kinds(),
        &tree,
        &chart,
        &colors,
    );
    check("treemap-tipo.svg", &image);
}

#[test]
fn treemap_by_age() {
    let tree = disk::tree();
    let chart = draw_treemap(&tree);
    let colors = colors(&tree, &chart, ColorBy::Age { now: disk::now() });
    let names = [
        "Até 1 mês",
        "Até 6 meses",
        "Até 1 ano",
        "Até 2 anos",
        "Mais de 2 anos",
    ];
    let legend = legend(names.into_iter().zip(Age::ALL.map(Tone::Age)));
    let image = svg::treemap("Treemap por idade", &legend, &tree, &chart, &colors);
    check("treemap-idade.svg", &image);
}

#[test]
fn treemap_by_depth() {
    let tree = disk::tree();
    let chart = draw_treemap(&tree);
    let colors = colors(&tree, &chart, ColorBy::Depth);
    let names = ["Nível 1", "Nível 2", "Nível 3", "Nível 4", "Nível 5"];
    let legend = legend(names.into_iter().zip((1..).map(Tone::Depth)));
    let image = svg::treemap(
        "Treemap por nível de pasta",
        &legend,
        &tree,
        &chart,
        &colors,
    );
    check("treemap-nivel.svg", &image);
}

#[test]
fn sunburst_by_kind() {
    let tree = disk::tree();
    let chart = draw_sunburst(&tree);
    let colors = colors(&tree, &chart, ColorBy::Kind);
    let image = svg::sunburst(
        "Sunburst por tipo de arquivo",
        &kinds(),
        &tree,
        &chart,
        &colors,
    );
    check("sunburst-tipo.svg", &image);
}
