use super::{ExplorePreferences, table_width};

#[test]
fn neither_side_is_squeezed() {
    assert_eq!(table_width(372., 1024.), 372.);
    assert_eq!(table_width(10., 1024.), 240.);
    assert_eq!(table_width(2_000., 1024.), 744.);
    // Em uma janela estreita demais para os dois mínimos, metade para cada um.
    assert_eq!(table_width(372., 400.), 200.);
    assert_eq!(table_width(372., 0.), 0.);
}

#[test]
fn an_old_file_keeps_the_usual_choices() {
    let usual = ExplorePreferences::default();
    assert_eq!(
        (usual.table_width, usual.chart),
        (372, super::ChartKind::Treemap)
    );
}
