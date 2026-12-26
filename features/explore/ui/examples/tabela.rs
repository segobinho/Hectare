//! Mostra a tabela com dados inventados, sem ler nenhum disco.
//!
//! `cargo run -p hectare-explore-ui --example tabela [itens]` abre a janela. Com
//! uma quantidade, usa uma árvore gerada desse tamanho.

use gpui_kit::{
    App, AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, TaskExt as _, Window, WindowBounds, WindowOptions,
    component::{TitleBar, v_flex},
    div, px, size,
};
use hectare_core::{Batch, ByteSize, Item, ItemPath, Timestamp, Tree, TreeBuilder, TreeError};
use hectare_design::{
    ActiveDesign as _, Assets, Design, Language, Library, Look, Mode, Part, TextSize, Zoom,
    load_fonts,
};
use hectare_explore_ui::{FileTable, bind_keys, breadcrumb, selection_bar};
use hectare_session::{Place, Session};
use hectare_testkit::large::LargeTree;
use std::{env, sync::Arc};

struct Example {
    session: Entity<Session>,
    table: Entity<FileTable>,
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
            .child(div().flex_1().min_h_0().child(self.table.clone()))
            .child(selection_bar(&self.session, None, cx))
    }
}

/// Uma pasta com tamanhos em gigabytes.
const FOLDERS: [(&str, &[(&str, f64)]); 9] = [
    (
        "Vídeos",
        &[
            ("Praia 11.mp4", 19.4),
            ("Praia 06.mp4", 9.3),
            ("Gravação 3.mkv", 7.7),
            ("Aniversário.mp4", 7.2),
            ("Praia 20.mp4", 6.6),
            ("Praia 21.mp4", 6.6),
            ("Praia 22.mp4", 6.0),
            ("Praia 23.mp4", 30.2),
        ],
    ),
    (
        "Jogos",
        &[("Corrida 4.pak", 40.0), ("Ilha perdida.pak", 38.0)],
    ),
    ("Fotos", &[("2023.zip", 12.0), ("2024.zip", 32.0)]),
    (
        "Downloads",
        &[("Instalador.exe", 12.0), ("Arquivo.zip", 20.0)],
    ),
    ("Projetos", &[("site antigo.zip", 28.0)]),
    ("Sistema", &[("Dados.dll", 27.0)]),
    ("Música", &[("Gravação.wav", 21.0)]),
    (
        "Documentos",
        &[(
            "Relatório anual consolidado com todos os anexos e revisões finais do departamento (cópia 2).pdf",
            16.0,
        )],
    ),
    ("Programas", &[("Editor.exe", 13.0)]),
];

fn invented() -> Result<Tree, TreeError> {
    let mut builder = TreeBuilder::new(b"C:\\")?;
    let ids = builder.dir_ids();
    let mut root = Batch::new(builder.root_dir());
    let mut inside = Vec::new();
    for (index, (folder, files)) in FOLDERS.into_iter().enumerate() {
        let id = ids.next()?;
        root.push(folder.as_bytes(), Item::dir(id))?;
        let mut batch = Batch::new(id);
        for (day, (name, size)) in files.iter().enumerate() {
            let size = ByteSize::new((size * f64::from(1 << 30)) as u64);
            let day = (index * 40 + day * 9) as i64;
            let date = Timestamp::from_unix(1_798_000_000 - day * 86_400);
            batch.push(name.as_bytes(), Item::file(size, size).with_modified(date))?;
        }
        inside.push(batch);
    }
    builder.add(&root)?;
    for batch in &inside {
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
            let folder = ItemPath::root().child("Vídeos".as_bytes());
            session.set_open(folder.clone(), true, cx);
            session.select(Some(folder.child("Aniversário.mp4".as_bytes())), cx);
        });
        let table = cx.new(|cx| FileTable::new(session.clone(), window, cx));
        window.focus(&gpui_kit::Focusable::focus_handle(&table, cx), cx);
        cx.new(|_| Example { session, table })
    })
    .detach_and_log_err(cx);
    Ok(())
}
