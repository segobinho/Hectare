use super::{Area, ChartKind, Coloring, Differences, Drawing, Request};
use hectare_core::{Batch, ByteSize, DirId, FileKind, Item, ItemPath, Preview, Tree, TreeBuilder};
use hectare_session::Content;
use hectare_testkit::nested::{dir, file, tree};
use hectare_viz::{Key, Point, Tone};
use std::sync::Arc;

const KINDS: [ChartKind; 2] = [ChartKind::Treemap, ChartKind::Sunburst];

fn path(names: &[&str]) -> ItemPath {
    names
        .iter()
        .fold(ItemPath::root(), |path, name| path.child(name.as_bytes()))
}

fn request(content: Content, folder: &[&str], kind: ChartKind) -> Request {
    Request {
        content,
        folder: path(folder),
        kind,
        coloring: Coloring::Kind,
        differences: None,
        area: Area {
            width: 600.,
            height: 400.,
            label: 18.,
        },
    }
}

/// `fotos` tem dois itens grandes e muitos pequenos demais para aparecer.
fn sample() -> Tree {
    let mut photos = vec![file("mar.jpg", 400_000), file("sol.jpg", 200_000)];
    photos.extend((0..500).map(|number| file(&format!("{number}.txt"), 1)));
    let items = [
        dir("fotos", photos),
        dir("filmes", vec![dir("antigos", vec![file("a.mp4", 300_000)])]),
        file("texto.txt", 100_000),
        file("nada", 0),
    ];
    tree(&items).unwrap()
}

fn draw(folder: &[&str], kind: ChartKind) -> Drawing {
    let content = Content::Ready(Arc::new(sample()));
    Drawing::build(request(content, folder, kind), None).unwrap()
}

/// Endereço da forma que representa um item.
fn shown(drawing: &Drawing, names: &[&str]) -> Option<Key> {
    let position = drawing.find(&path(names))?;
    Some(drawing.mark(position)?.key)
}

#[test]
fn an_item_and_its_shape_lead_to_each_other() {
    for kind in KINDS {
        for folder in [&[][..], &["fotos"], &["filmes"]] {
            let drawing = draw(folder, kind);
            assert!(drawing.len() > 2);
            for position in 1..drawing.len() {
                let key = drawing.mark(position).unwrap().key;
                if let Key::Item(_) = key {
                    let path = drawing.path(key).unwrap();
                    assert_eq!(drawing.find(&path), Some(position), "{path:?}");
                }
            }
        }
    }
}

#[test]
fn a_hidden_item_leads_to_the_sum_of_the_smaller_ones() {
    for kind in KINDS {
        let drawing = draw(&[], kind);
        let photos = drawing.tree.find(&path(&["fotos"])).unwrap();
        let sum = Key::Smaller(photos);
        assert_eq!(shown(&drawing, &["fotos", "7.txt"]), Some(sum));
        assert_eq!(drawing.path(sum), Some(path(&["fotos"])));
        assert_eq!(shown(&drawing, &["não existe"]), None);
        assert_eq!(shown(&drawing, &[]), None);
        // Fora da pasta aberta não há o que marcar.
        assert_eq!(shown(&draw(&["filmes"], kind), &["fotos"]), None);
    }
}

#[test]
fn a_closed_folder_stands_for_what_is_inside() {
    let content = Content::Ready(Arc::new(sample()));
    let mut request = request(content, &[], ChartKind::Treemap);
    (request.area.width, request.area.height) = (4., 4.);
    let drawing = Drawing::build(request, None).unwrap();
    let videos = drawing.tree.find(&path(&["filmes"])).unwrap();
    let old = shown(&drawing, &["filmes", "antigos", "a.mp4"]);
    assert!(
        [
            Some(Key::Item(videos)),
            Some(Key::Smaller(drawing.tree.root().id()))
        ]
        .contains(&old),
        "{old:?}"
    );
}

#[test]
fn the_open_folder_is_not_a_target() {
    for kind in KINDS {
        let drawing = draw(&[], kind);
        // No sunburst, o centro. No treemap, um ponto fora dele.
        let point = match kind {
            ChartKind::Sunburst => Point { x: 300., y: 200. },
            ChartKind::Treemap => Point { x: -1., y: 5. },
        };
        assert_eq!(drawing.hit(point), None);
        let hits = (0..600).step_by(7).flat_map(|x| {
            let drawing = &drawing;
            (0..400).step_by(7).filter_map(move |y| {
                drawing.hit(Point {
                    x: x as f32,
                    y: y as f32,
                })
            })
        });
        assert!(hits.count() > 1_000);
    }
}

#[test]
fn another_color_keeps_the_shapes() {
    let first = draw(&[], ChartKind::Treemap);
    let mut request = first.request.clone();
    request.coloring = Coloring::Depth;
    let second = Drawing::build(request.clone(), Some(&first)).unwrap();
    assert!(Arc::ptr_eq(&first.shapes, &second.shapes));
    assert!(second.tones.contains(&Tone::Depth(1)));
    request.area.width = 700.;
    let third = Drawing::build(request, Some(&second)).unwrap();
    assert!(!Arc::ptr_eq(&second.shapes, &third.shapes));
}

/// Durante a leitura, a pasta `b` já foi encontrada e ainda não foi lida.
#[test]
fn differences_change_the_colors_and_keep_the_shapes() {
    let tree = Arc::new(sample());
    let kinds = request(Content::Ready(tree.clone()), &[], ChartKind::Treemap);
    let plain = Drawing::build(kinds.clone(), None).unwrap();
    assert_eq!(plain.difference(plain.mark(1).unwrap().key), None);
    let text = tree.find(&path(&["texto.txt"])).unwrap();
    let find = move |id| (id != text).then_some(-3);
    let mut changed = kinds;
    changed.differences = Some(Differences::new(find));
    assert!(!plain.request.is_same(&changed));
    let drawing = Drawing::build(changed.clone(), Some(&plain)).unwrap();
    assert!(Arc::ptr_eq(&drawing.shapes, &plain.shapes));
    let tone = |names| drawing.tones[drawing.find(&path(names)).unwrap()];
    assert_eq!(tone(&["fotos"]), Tone::Shrank);
    assert_eq!(tone(&["texto.txt"]), Tone::Unknown);
    assert_eq!(
        drawing.difference(shown(&drawing, &["fotos"]).unwrap()),
        Some(-3)
    );

    // A mesma comparação não é calculada de novo, e outra é.
    assert!(drawing.request.is_same(&changed));
    changed.differences = Some(Differences::new(find));
    assert!(!drawing.request.is_same(&changed));
}

fn live(folder: &ItemPath) -> Content {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let root = builder.root_dir();
    let ids = builder.dir_ids();
    let [a, b] = [(); 2].map(|()| ids.next().unwrap());
    let size = |size| Item::file(ByteSize::new(size), ByteSize::new(size));
    let add = |builder: &mut TreeBuilder, dir: DirId, items: &[(&str, Item)]| {
        let mut batch = Batch::new(dir);
        for (name, item) in items {
            batch.push(name.as_bytes(), *item).unwrap();
        }
        builder.add(&batch).unwrap();
    };
    add(
        &mut builder,
        root,
        &[("a", Item::dir(a)), ("x.mp4", size(500_000))],
    );
    add(
        &mut builder,
        a,
        &[("b", Item::dir(b)), ("y.jpg", size(300_000))],
    );
    add(&mut builder, b, &[("z.rs", size(200_000))]);
    let tree = Arc::new(builder.outline(folder, 6).unwrap());
    let outline = hectare_core::Outline {
        folder: folder.clone(),
        tree,
    };
    Content::Live(Arc::new(Preview {
        outline: Some(outline),
        ..Preview::default()
    }))
}

#[test]
fn a_live_chart_uses_addresses_from_the_real_root() {
    let folder = path(&["a"]);
    for kind in KINDS {
        let drawing = Drawing::build(request(live(&folder), &["a"], kind), None).unwrap();
        let position = drawing.find(&path(&["a", "b", "z.rs"])).unwrap();
        let key = drawing.mark(position).unwrap().key;
        assert_eq!(drawing.path(key), Some(path(&["a", "b", "z.rs"])));
        assert_eq!(drawing.mark(0).unwrap().size, ByteSize::new(500_000));
        // O retrato de outra pasta não serve.
        assert!(Drawing::build(request(live(&folder), &[], kind), None).is_none());
    }
}

#[test]
fn a_closed_folder_has_no_kind_while_reading() {
    // O sunburst para antes do último nível.
    let mut deep = file("foto.jpg", 300_000);
    for level in (1..=9).rev() {
        deep = dir(&level.to_string(), vec![deep]);
    }
    let tree = Arc::new(tree(&[deep, file("x.mp4", 500_000)]).unwrap());
    let outline = hectare_core::Outline {
        folder: ItemPath::root(),
        tree: tree.clone(),
    };
    let live = Content::Live(Arc::new(Preview {
        outline: Some(outline),
        ..Preview::default()
    }));
    let closed = |content, coloring| {
        let mut request = request(content, &[], ChartKind::Sunburst);
        request.coloring = coloring;
        let drawing = Drawing::build(request, None).unwrap();
        // O item do fundo é representado pela pasta fechada em que ele está.
        let names = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "foto.jpg"];
        let folder = drawing.find(&path(&names)).unwrap();
        assert!(drawing.inside(folder).is_empty());
        let video = drawing.find(&path(&["x.mp4"])).unwrap();
        (drawing.tones[folder], drawing.tones[video])
    };
    let [image, video] = [FileKind::Image, FileKind::Video].map(Tone::Kind);
    let ready = Content::Ready(tree);
    assert_eq!(closed(ready, Coloring::Kind), (image, video));
    assert_eq!(closed(live.clone(), Coloring::Kind), (Tone::Smaller, video));
    // O nível não depende do que falta ler.
    let (folder, _) = closed(live, Coloring::Depth);
    assert!(matches!(folder, Tone::Depth(_)), "{folder:?}");
}

#[test]
fn neighbours_and_levels_can_be_walked() {
    for kind in KINDS {
        let drawing = draw(&[], kind);
        let at = |names: &[&str]| drawing.find(&path(names)).unwrap();
        let first = drawing.inside(at(&["fotos"]))[0];
        assert_eq!(drawing.path(first), Some(path(&["fotos", "mar.jpg"])));
        assert_eq!(
            drawing.around(at(&["fotos", "mar.jpg"])),
            Some(at(&["fotos"]))
        );
        assert_eq!(drawing.around(at(&["fotos"])), Some(0));
        assert_eq!(drawing.around(0), None);
    }
}

#[test]
fn every_shape_has_the_size_of_its_item() {
    for kind in KINDS {
        let drawing = draw(&[], kind);
        for position in 0..drawing.len() {
            let mark = drawing.mark(position).unwrap();
            let inside: u64 = drawing
                .inside(position)
                .iter()
                .filter_map(|key| drawing.mark(drawing.position(*key)?))
                .map(|mark| mark.size.bytes())
                .sum();
            if let Key::Item(id) = mark.key {
                assert_eq!(mark.size, drawing.tree.get(id).unwrap().disk());
            }
            assert!(inside == 0 || inside == mark.size.bytes());
        }
    }
}

#[test]
#[ignore = "mede tempo, então só vale com --release"]
fn a_folder_with_a_million_items_is_drawn_fast() {
    let mut builder = TreeBuilder::new(b"/").unwrap();
    let total = 1_000_000_u32;
    for start in (0..total).step_by(4096) {
        let mut batch = Batch::new(builder.root_dir());
        let end = (start + 4096).min(total);
        for file in start..end {
            // Poucos arquivos enormes e muitos pequenos, como em um disco.
            let size = ByteSize::new(1 + 4_000_000_000 / (1 + u64::from(file)));
            let name = format!("{}.mp4", file.wrapping_mul(2_654_435_761));
            batch.push(name.as_bytes(), Item::file(size, size)).unwrap();
        }
        if end < total {
            batch.mark_continues();
        }
        builder.add(&batch).unwrap();
    }
    let content = Content::Ready(Arc::new(builder.finish().unwrap()));
    for kind in KINDS {
        let mut request = request(content.clone(), &[], kind);
        (request.area.width, request.area.height) = (1_900., 1_000.);
        let start = std::time::Instant::now();
        let drawing = Drawing::build(request, None).unwrap();
        let spent = start.elapsed();
        println!("{kind:?}: {} formas em {spent:?}", drawing.len());
        assert!(spent.as_millis() <= 100, "{kind:?}: {spent:?}");
    }
}
