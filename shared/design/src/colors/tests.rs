use super::{behind, steps, text_on};
use crate::{
    color::Color,
    library::Library,
    theme::{Mode, Palette},
};

/// Matrizes de Machado, Oliveira e Fernandes (2009), para a perda total de um
/// tipo de cone, em RGB linear.
const VISIONS: [(&str, [[f64; 3]; 3]); 4] = [
    ("comum", [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
    (
        "protanopia",
        [
            [0.152_286, 1.052_583, -0.204_868],
            [0.114_503, 0.786_281, 0.099_216],
            [-0.003_882, -0.048_116, 1.051_998],
        ],
    ),
    (
        "deuteranopia",
        [
            [0.367_322, 0.860_646, -0.227_968],
            [0.280_085, 0.672_501, 0.047_413],
            [-0.011_820, 0.042_940, 0.968_881],
        ],
    ),
    (
        "tritanopia",
        [
            [1.255_528, -0.076_749, -0.178_779],
            [-0.078_411, 0.930_809, 0.147_602],
            [0.004_733, 0.691_367, 0.303_900],
        ],
    ),
];

fn linear(color: Color) -> [f64; 3] {
    color.channels().map(|channel| {
        let value = f64::from(channel);
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    })
}

fn apply(matrix: &[[f64; 3]; 3], value: [f64; 3]) -> [f64; 3] {
    matrix.map(|row| row.iter().zip(value).map(|(a, b)| a * b).sum())
}

/// Cor em `OKLab`, em que a distância acompanha a diferença percebida.
fn oklab(linear: [f64; 3]) -> [f64; 3] {
    const TO_CONES: [[f64; 3]; 3] = [
        [0.412_221_470_8, 0.536_332_536_3, 0.051_445_992_9],
        [0.211_903_498_2, 0.680_699_545_1, 0.107_396_956_6],
        [0.088_302_461_9, 0.281_718_837_6, 0.629_978_700_5],
    ];
    const TO_LAB: [[f64; 3]; 3] = [
        [0.210_454_255_3, 0.793_617_785_0, -0.004_072_046_8],
        [1.977_998_495_1, -2.428_592_205_0, 0.450_593_709_9],
        [0.025_904_037_1, 0.782_771_766_2, -0.808_675_766_0],
    ];
    apply(&TO_LAB, apply(&TO_CONES, linear).map(f64::cbrt))
}

/// Diferença entre duas cores, de 0 a cerca de 100.
fn difference(a: Color, b: Color, vision: &[[f64; 3]; 3]) -> f64 {
    let [a, b] = [a, b]
        .map(|color| oklab(apply(vision, linear(color)).map(|channel| channel.clamp(0.0, 1.0))));
    let sum: f64 = a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum();
    100.0 * sum.sqrt()
}

/// Chama `check` com as cores de cada tema do programa, claro e escuro.
fn every_theme(check: impl Fn(&str, &Palette)) {
    for entry in Library::load(None).themes {
        for mode in [Mode::Light, Mode::Dark] {
            let name = format!("{} {mode:?}", entry.id);
            check(&name, entry.theme.palette(mode));
        }
    }
}

#[test]
fn chart_shapes_stand_out_from_what_is_behind() {
    every_theme(|name, palette| {
        let kinds = palette.kinds.into_iter();
        for color in kinds.chain(palette.changes).chain(steps(palette)) {
            for back in behind(palette) {
                let contrast = color.contrast(back);
                assert!(
                    contrast >= 3.,
                    "{name} {color:?} em {back:?}: {contrast:.2}"
                );
            }
            let ink = color.contrast(text_on(color));
            assert!(ink >= 4.5, "{name} texto em {color:?}: {ink:.2}");
        }
        let ink = palette.text.contrast(palette.divider);
        assert!(ink >= 4.5, "{name} texto no que não tem cor: {ink:.2}");
        for back in behind(palette) {
            let edge = palette.border.contrast(back);
            assert!(edge >= 3., "{name} contorno em {back:?}: {edge:.2}");
        }
    });
}

#[test]
fn every_pair_of_kinds_stays_distinct_in_color_blindness() {
    every_theme(|name, palette| {
        for (vision, matrix) in &VISIONS {
            let least = if *vision == "comum" { 15.0 } else { 8.0 };
            for (index, &a) in palette.kinds.iter().enumerate() {
                for &b in &palette.kinds[index + 1..] {
                    let found = difference(a, b, matrix);
                    assert!(
                        found >= least,
                        "{name} {a:?} e {b:?}, visão {vision}: {found:.1}"
                    );
                }
            }
        }
    });
}

/// O texto com o sinal e a legenda completam a cor, então o limite entre as duas
/// mudanças e o cinza é menor.
#[test]
fn changes_stay_distinct_in_color_blindness() {
    every_theme(|name, palette| {
        let [larger, smaller, same] = palette.changes;
        for (vision, matrix) in &VISIONS {
            for (a, b, least) in [
                (larger, smaller, 10.0),
                (larger, same, 10.0),
                (smaller, same, 5.0),
            ] {
                let found = difference(a, b, matrix);
                assert!(
                    found >= least,
                    "{name} {a:?} e {b:?}, visão {vision}: {found:.1}"
                );
            }
        }
    });
}

#[test]
fn steps_go_one_way_in_every_vision() {
    every_theme(|name, palette| {
        let colors = steps(palette);
        for (vision, matrix) in &VISIONS {
            let light = colors.map(|color| oklab(apply(matrix, linear(color)))[0]);
            let up = light[4] > light[0];
            for pair in light.windows(2) {
                let step = if up {
                    pair[1] - pair[0]
                } else {
                    pair[0] - pair[1]
                };
                assert!(step >= 0.05, "{name} {vision}: {light:.2?}");
            }
        }
    });
}
