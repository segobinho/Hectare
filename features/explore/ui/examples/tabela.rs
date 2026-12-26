//! Mostra a tabela e os gráficos com dados inventados, sem ler nenhum disco.
//!
//! `cargo run -p hectare-explore-ui --example tabela [itens]` abre a janela. Com
//! uma quantidade, usa uma árvore gerada desse tamanho. As variáveis `TEMA`,
//! `MODO=claro`, `GRAFICO=sunburst` e `COR=idade` ou `nivel` mudam a aparência.

use gpui_kit::{
    App, AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, TaskExt as _, Window, WindowBounds, WindowOptions,
    component::{TitleBar, h_flex, v_flex},
    div, px, size,
};
use hectare_core::{Batch, ByteSize, Item, ItemPath, Timestamp, Tree, TreeBuilder, TreeError};
use hectare_design::{
    ActiveDesign as _, Assets, Design, Language, Library, Look, Mode, Part, Space, TextSize, Zoom,
    load_fonts,
};
use hectare_explore_ui::{
    ChartKind, Coloring, ExplorePreferences, Explorer, bind_keys, breadcrumb, chart_controls,
    selection_bar,
};
use hectare_session::{DiskSpace, Place, Session};
use hectare_testkit::large::LargeTree;
use std::{env, sync::Arc};

struct Example {
    session: Entity<Session>,
    explorer: Entity<Explorer>,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let design = cx.design();
        v_flex()
            .size_full()
            .bg(design.colors.background)
            .text_color(design.colors.text)
            .font_family(design.font.clone())
            .text_size(design.text(TextSize::Body))
            .child(
                TitleBar::new()
                    .h(design.part(Part::Bar))
                    .bg(design.colors.bar)
                    .text_color(design.colors.bar_text)
                    .child(breadcrumb(&self.session, |_, _| {}, cx)),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .h(design.part(Part::Tabs))
                    .px(design.space(Space::Medium))
                    .justify_end()
                    .border_b_1()
                    .border_color(design.colors.divider)
                    .child(chart_controls(&self.explorer, cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.explorer.clone()),
            )
            .child(selection_bar(&self.session, None, cx))
    }
}

/// Arquivos inventados: nome, extensões, quantidade e total em gigabytes.
type Files = (&'static str, &'static [&'static str], u32, f64);

/// Uma pasta, com os arquivos e as pastas dentro dela.
type Folder = (
    &'static str,
    &'static [Files],
    &'static [(&'static str, Files)],
);

const FOLDERS: [Folder; 9] = [
    ("Vídeos", &[("Praia", &["mp4"], 18, 93.0)], &[]),
    (
        "Jogos",
        &[],
        &[
            ("Corrida 4", ("Pista", &["pak", "pak", "mp4"], 12, 27.0)),
            ("Ilha perdida", ("Dados", &["pak", "wav", "dll"], 14, 27.0)),
            ("Mundo aberto", ("Mapa", &["dll", "pak", "wav"], 11, 24.0)),
        ],
    ),
    (
        "Fotos",
        &[("Panorama", &["jpg"], 1, 13.0)],
        &[
            ("2023", ("IMG", &["jpg"], 22, 16.0)),
            ("2024", ("IMG", &["jpg"], 24, 15.0)),
        ],
    ),
    (
        "Downloads",
        &[("Arquivo", &["zip", "exe", "zip", "pdf"], 20, 32.0)],
        &[],
    ),
    (
        "Projetos",
        &[],
        &[
            ("loja", ("modulo", &["rs", "bin", "rs"], 16, 11.0)),
            ("site antigo", ("pagina", &["html", "js", "dat"], 15, 9.0)),
            ("aplicativo", ("tela", &["kt", "kt", "dat"], 16, 8.0)),
        ],
    ),
    (
        "Sistema",
        &[("Componente", &["dll", "dat", "sys"], 34, 27.0)],
        &[],
    ),
    ("Música", &[("Faixa", &["flac", "mp3"], 30, 21.0)], &[]),
    (
        "Documentos",
        &[("Relatório", &["pdf", "docx"], 26, 16.0)],
        &[],
    ),
    ("Programas", &[("Editor", &["exe", "dll"], 20, 13.0)], &[]),
];

/// Põe em `batch` arquivos cada vez menores.
fn fill(batch: &mut Batch, files: &Files, seed: u32) -> Result<(), TreeError> {
    let (name, extensions, count, total) = files;
    let weight = |index: u32| 1.0 / (f64::from(index) + 2.0);
    let sum: f64 = (0..*count).map(weight).sum();
    for index in 0..*count {
        let size = total * weight(index) / sum * f64::from(1 << 30);
        let size = ByteSize::new(size as u64);
        let day = i64::from((index * 131 + seed * 57) % 1_100);
        let date = Timestamp::from_unix(1_798_000_000 - day * 86_400);
        let extension = extensions[index as usize % extensions.len()];
        let name = format!("{name} {:02}.{extension}", index + 1);
        batch.push(name.as_bytes(), Item::file(size, size).with_modified(date))?;
    }
    Ok(())
}

fn invented() -> Result<Tree, TreeError> {
    let mut builder = TreeBuilder::new(b"C:\\")?;
    let ids = builder.dir_ids();
    let mut root = Batch::new(builder.root_dir());
    let mut batches = Vec::new();
    for (seed, (name, files, folders)) in (0..).zip(&FOLDERS) {
        let id = ids.next()?;
        root.push(name.as_bytes(), Item::dir(id))?;
        let mut batch = Batch::new(id);
        for files in *files {
            fill(&mut batch, files, seed)?;
        }
        let mut inside = Vec::new();
        for (name, files) in *folders {
            let id = ids.next()?;
            batch.push(name.as_bytes(), Item::dir(id))?;
            let mut deeper = Batch::new(id);
            fill(&mut deeper, files, seed)?;
            inside.push(deeper);
        }
        batches.push(batch);
        batches.append(&mut inside);
    }
    builder.add(&root)?;
    for batch in &batches {
        builder.add(batch)?;
    }
    builder.finish()
}

fn main() {
    let items = env::args().nth(1).and_then(|items| items.parse().ok());
    let tree = match items {
        Some(items) => LargeTree::new(items, 42).build(),
        None => invented(),
    };
    let tree = match tree {
        Ok(tree) => Arc::new(tree),
        Err(error) => panic!("{error}"),
    };
    gpui_kit::application().with_assets(Assets).run(move |cx| {
        if let Err(error) = open(tree, cx) {
            panic!("{error}");
        }
    });
}

fn open(tree: Arc<Tree>, cx: &mut App) -> gpui_kit::Result<()> {
    gpui_kit::init(cx);
    load_fonts(cx)?;
    bind_keys(cx);
    let look = Look {
        theme: env::var("TEMA").unwrap_or_else(|_| "aerial".into()),
        mode: if env::var("MODO").is_ok_and(|mode| mode == "claro") {
            Mode::Light
        } else {
            Mode::Dark
        },
        zoom: Zoom::Normal,
        language: Language::Portuguese,
        animations: None,
    };
    Design::apply(look, Library::load(None), cx);
    let bounds = Bounds::centered(None, size(px(1024.), px(640.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        ..TitleBar::window_options()
    };
    gpui_kit::open_window(options, cx, move |window, cx| {
        window.set_window_title("Hectare: tabela de exemplo");
        let session = cx.new(|_| Session::default());
        session.update(cx, |session, cx| {
            let place = Place {
                path: "C:\\".into(),
                name: "Disco C:".into(),
            };
            let reading = session.start(place, cx);
            session.show_tree(reading, tree, cx);
            let gigabytes = |count: u64| ByteSize::new(count << 30);
            let disk = DiskSpace {
                total: gigabytes(500),
                free: gigabytes(140),
            };
            session.set_disk(Some(disk), cx);
            let folder = ItemPath::root().child("Vídeos".as_bytes());
            session.set_open(folder.clone(), true, cx);
            session.select(Some(folder.child("Praia 01.mp4".as_bytes())), cx);
        });
        let preferences = ExplorePreferences {
            chart: match env::var("GRAFICO").as_deref() {
                Ok("sunburst") => ChartKind::Sunburst,
                _ => ChartKind::Treemap,
            },
            coloring: match env::var("COR").as_deref() {
                Ok("idade") => Coloring::Age,
                Ok("nivel") => Coloring::Depth,
                _ => Coloring::Kind,
            },
            ..ExplorePreferences::default()
        };
        let explorer = cx.new(|cx| Explorer::new(session.clone(), preferences, window, cx));
        window.focus(&gpui_kit::Focusable::focus_handle(&explorer, cx), cx);
        cx.new(|_| Example { session, explorer })
    })
    .detach_and_log_err(cx);
    Ok(())
}
