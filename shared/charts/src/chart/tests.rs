use super::{ChartKind, Charts, Coloring, LIVE_INTERVAL};
use gpui_kit::{
    AppContext as _, Entity, TestAppContext, VisualTestContext, test::TestWindowExt as _,
};
use hectare_core::{ItemPath, Outline, Preview};
use hectare_design::{Design, Library, Look};
use hectare_session::{Place, Reading, Session};
use hectare_testkit::nested::{dir, file, tree};
use hectare_viz::Key;
use std::{rc::Rc, sync::Arc, time::Duration};

fn open(
    cx: &mut TestAppContext,
) -> (
    Entity<Session>,
    Reading,
    Entity<Charts>,
    &mut VisualTestContext,
) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        Design::apply(Look::default(), Library::load(None), cx);
    });
    let session = cx.update(|cx| cx.new(|_| Session::default()));
    let reading = session.update(cx, |session, cx| {
        let place = Place {
            path: "/dados".into(),
            name: "Dados".into(),
        };
        session.start(place, cx)
    });
    let (charts, cx) = cx.add_window_view(|_, cx| {
        let (kind, coloring) = (ChartKind::default(), Coloring::default());
        Charts::new(
            session.clone(),
            kind,
            coloring,
            Rc::new(|menu, _, _, _, _| menu),
            cx,
        )
    });
    frame(cx);
    (session, reading, charts, cx)
}

fn frame(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
}

fn is_moving(charts: &Entity<Charts>, cx: &mut VisualTestContext) -> bool {
    cx.update(|_, cx| charts.read(cx).picture.read(cx).is_moving())
}

/// Entra em `fotos` com uma árvore pronta.
fn enter_photos(cx: &mut TestAppContext) -> (Entity<Charts>, &mut VisualTestContext) {
    let (session, reading, charts, cx) = open(cx);
    let items = [
        dir("fotos", vec![file("mar", 40_000), file("sol", 20_000)]),
        file("texto", 30_000),
    ];
    let tree = Arc::new(tree(&items).unwrap());
    session.update(cx, |session, cx| session.show_tree(reading, tree, cx));
    frame(cx);
    assert!(
        !is_moving(&charts, cx),
        "o primeiro gráfico não tem de onde vir"
    );
    session.update(cx, |session, cx| {
        session.enter(ItemPath::root().child(b"fotos"), cx);
    });
    cx.run_until_parked();
    (charts, cx)
}

#[gpui_kit::test]
fn entering_a_folder_moves_the_shapes_for_a_moment(cx: &mut TestAppContext) {
    let (charts, cx) = enter_photos(cx);
    assert!(is_moving(&charts, cx));
    frame(cx);
    cx.executor().advance_clock(Duration::from_millis(100));
    frame(cx);
    assert!(is_moving(&charts, cx));
    cx.executor().advance_clock(Duration::from_millis(100));
    charts.update(cx, |charts, cx| {
        charts.picture.update(cx, |_, cx| cx.notify())
    });
    frame(cx);
    assert!(!is_moving(&charts, cx));
}

#[gpui_kit::test]
fn a_new_size_does_not_cut_the_movement(cx: &mut TestAppContext) {
    let (charts, cx) = enter_photos(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(900.), gpui_kit::px(500.)));
    for _ in 0..3 {
        frame(cx);
    }
    let width = cx.update(|_, cx| {
        let drawing = charts.read(cx).drawing(cx).unwrap();
        drawing.request.area.width
    });
    assert_eq!(width, 900.);
    assert!(is_moving(&charts, cx));
}

#[gpui_kit::test]
fn nothing_moves_without_animations(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (charts, cx) = enter_photos(cx);
    assert!(!is_moving(&charts, cx));
}

#[gpui_kit::test]
fn a_reading_changes_the_chart_a_few_times_a_second(cx: &mut TestAppContext) {
    let (session, reading, charts, cx) = open(cx);
    let show = |size, cx: &mut VisualTestContext| {
        let tree = Arc::new(tree(&[file("a", size), file("b", 9_000)]).unwrap());
        let outline = Some(Outline {
            folder: ItemPath::root(),
            tree,
        });
        let preview = Arc::new(Preview {
            outline,
            ..Preview::default()
        });
        session.update(cx, |session, cx| session.show_preview(reading, preview, cx));
        frame(cx);
    };
    let total = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let drawing = charts.read(cx).drawing(cx).unwrap();
            drawing.mark(0).unwrap().size.bytes()
        })
    };
    show(10_000, cx);
    assert_eq!(total(cx), 19_000);
    // O segundo chega cedo demais e espera a vez.
    show(20_000, cx);
    assert_eq!(total(cx), 19_000);
    show(30_000, cx);
    cx.executor().advance_clock(LIVE_INTERVAL);
    frame(cx);
    assert_eq!(total(cx), 39_000);
    assert!(!is_moving(&charts, cx));
    // O resultado final não espera.
    let tree = Arc::new(tree(&[file("a", 50_000)]).unwrap());
    session.update(cx, |session, cx| session.show_tree(reading, tree, cx));
    frame(cx);
    cx.executor().advance_clock(LIVE_INTERVAL);
    frame(cx);
    assert_eq!(total(cx), 50_000);
}

#[gpui_kit::test]
fn the_smaller_items_select_their_folder(cx: &mut TestAppContext) {
    let (session, reading, charts, cx) = open(cx);
    let many = |count| (0..count).map(|number| file(&format!("{number}.txt"), 1));
    let mut photos = vec![file("mar", 1_000_000)];
    photos.extend(many(900));
    let mut items = vec![dir("fotos", photos), file("texto", 1_000_000)];
    items.extend(many(900));
    let tree = Arc::new(tree(&items).unwrap());
    let photos = ItemPath::root().child(b"fotos");
    let folder = tree.find(&photos).unwrap();
    let root = tree.root().id();
    session.update(cx, |session, cx| session.show_tree(reading, tree, cx));
    frame(cx);
    let click = |folder, cx: &mut VisualTestContext| {
        charts.update(cx, |charts, cx| {
            let key = Key::Smaller(folder);
            assert!(charts.drawing(cx).unwrap().position(key).is_some());
            charts.select(Some(key), cx);
        });
        session.read_with(cx, |session, _| session.selected().cloned())
    };
    assert_eq!(click(folder, cx), Some(photos));
    // Os da pasta aberta não têm uma pasta para marcar.
    assert_eq!(click(root, cx), None);
}
