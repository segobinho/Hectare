//! Mede os quadros da tela com uma pasta de um milhão de arquivos inventados e
//! um gráfico cheio.
//!
//! `cargo run --release -p hectare-explore-ui --example medir` rola a tabela,
//! troca a ordem, passa o mouse no gráfico, entra em pastas, imita uma leitura e
//! escreve os tempos no terminal. Com `GRAFICO=sunburst`, usa o sunburst. Deixe
//! a janela visível e não mexa no mouse.

use gpui_kit::{
    App, AppContext as _, Bounds, Entity, MouseMoveEvent, PlatformInput, ScrollDelta, ScrollEvent,
    TaskExt as _, Window, WindowBounds, WindowOptions, point, px, size,
};
use hectare_core::{
    Batch, ByteSize, Item, ItemPath, Outline, Preview, SortKey, Timestamp, Tree, TreeBuilder,
    TreeError,
};
use hectare_design::{Assets, Design, Library, Look, load_fonts};
use hectare_explore_ui::{ChartKind, ExplorePreferences, Explorer, bind_keys};
use hectare_session::{Place, Reading, Session};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const FILES: u32 = 1_000_000;
const FRAMES: usize = 600;

/// O que a janela faz enquanto os quadros são medidos.
#[derive(Clone, Copy, Debug)]
enum Phase {
    /// Rola algumas linhas por quadro.
    Scroll,
    /// Rola milhares de linhas por quadro, e nenhuma se repete.
    Jump,
    /// Troca a ordem a cada 100 quadros.
    Sort,
    /// Passa o mouse por formas diferentes a cada quadro.
    Hover,
    /// Entra em uma pasta e sai dela, com a transição.
    Enter,
    /// Troca o gráfico no ritmo de uma leitura.
    Live,
}

const PHASES: [Phase; 6] = [
    Phase::Scroll,
    Phase::Jump,
    Phase::Sort,
    Phase::Hover,
    Phase::Enter,
    Phase::Live,
];

/// Pastas pequenas ao lado da pasta grande, e arquivos em cada uma.
const FOLDERS: u32 = 100;
const FILES_IN_FOLDER: u32 = 98;
const LARGE: &[u8] = b"Muitos";

struct Measure {
    session: Entity<Session>,
    phase: usize,
    last: Instant,
    frames: Vec<Duration>,
    /// Retratos de uma leitura, mostrados um depois do outro.
    previews: [Arc<Preview>; 2],
    reading: Option<Reading>,
}

impl Measure {
    fn frame(mut self, window: &mut Window, cx: &mut App) {
        self.frames.push(self.last.elapsed());
        self.last = Instant::now();
        let phase = PHASES[self.phase];
        if self.frames.len() == FRAMES {
            report(phase, &mut self.frames);
            self.phase += 1;
            if self.phase == PHASES.len() {
                cx.quit();
                return;
            }
            self.prepare(cx);
        }
        let count = self.frames.len();
        match phase {
            Phase::Scroll => scroll(-90., window, cx),
            Phase::Jump => scroll(-40_000., window, cx),
            Phase::Sort if count.is_multiple_of(100) => {
                const KEYS: [SortKey; 2] = [SortKey::Name, SortKey::Modified];
                let key = KEYS[count / 100 % 2];
                self.session
                    .update(cx, |session, cx| session.sort_by(key, cx));
            }
            Phase::Hover => hover(count, window, cx),
            Phase::Enter if count.is_multiple_of(60) => self.session.update(cx, |session, cx| {
                if session.folder().is_root() {
                    session.enter(ItemPath::root().child(b"Pasta 000"), cx);
                } else {
                    session.go_up(cx);
                }
            }),
            Phase::Live if count.is_multiple_of(15) => {
                let preview = self.previews[count / 15 % 2].clone();
                self.session.update(cx, |session, cx| {
                    let place = session.place().cloned();
                    if let Some(reading) = self.reading {
                        session.show_preview(reading, preview, cx);
                    } else if let Some(place) = place {
                        session.close(cx);
                        self.reading = Some(session.start(place, cx));
                    }
                });
            }
            Phase::Sort | Phase::Enter | Phase::Live => {}
        }
        window.on_next_frame(move |window, cx| self.frame(window, cx));
        window.refresh();
    }
}

impl Measure {
    /// O que muda na sessão antes de uma fase.
    fn prepare(&self, cx: &mut App) {
        if matches!(PHASES[self.phase], Phase::Hover) {
            self.session.update(cx, |session, cx| session.go_up(cx));
        }
    }
}

fn hover(count: usize, window: &mut Window, cx: &mut App) {
    // Passos grandes, para nunca parar na mesma forma.
    let part = |step: usize, size: f32| (count * step % 100) as f32 / 100. * size;
    let event = MouseMoveEvent {
        position: point(px(400. + part(37, 1_150.)), px(20. + part(61, 780.))),
        ..MouseMoveEvent::default()
    };
    window.dispatch_event(PlatformInput::MouseMove(event), cx);
}

fn scroll(pixels: f32, window: &mut Window, cx: &mut App) {
    let event = ScrollEvent {
        position: point(px(400.), px(300.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(pixels))),
        ..Default::default()
    };
    window.dispatch_event(PlatformInput::Scroll(event), cx);
}

fn report(phase: Phase, frames: &mut Vec<Duration>) {
    // Os primeiros incluem a abertura da janela.
    frames.drain(..20);
    frames.sort_unstable();
    let at = |percent: usize| frames[(frames.len() - 1) * percent / 100].as_secs_f64() * 1000.;
    let (half, most, all) = (at(50), at(95), at(100));
    println!("{phase:?}: metade {half:.1} ms, 95% {most:.1} ms, pior {all:.1} ms");
    frames.clear();
}

fn invented(is_sunburst: bool) -> Result<Tree, TreeError> {
    let mut builder = TreeBuilder::new(b"C:\\")?;
    let ids = builder.dir_ids();
    let large = ids.next()?;
    let mut root = Batch::new(builder.root_dir());
    root.push(LARGE, Item::dir(large))?;
    let mut folders = Vec::new();
    for folder in 0..FOLDERS {
        let id = ids.next()?;
        root.push(format!("Pasta {folder:03}").as_bytes(), Item::dir(id))?;
        let mut batch = Batch::new(id);
        for file in 0..FILES_IN_FOLDER {
            let size = ByteSize::new(u64::from(40 + file % 20) << 32);
            let kind = ["mp4", "jpg", "mp3", "pdf", "zip", "exe", "rs", "dat"][file as usize % 8];
            let name = format!("Arquivo {file:03}.{kind}");
            batch.push(name.as_bytes(), Item::file(size, size))?;
        }
        // No treemap, tantos níveis só tirariam espaço dos arquivos.
        let mut inner = Vec::new();
        if is_sunburst {
            batch = Batch::new(id);
            for branch in 0..4 {
                let mut inside = ids.next()?;
                batch.push(format!("Ramo {branch}").as_bytes(), Item::dir(inside))?;
                for level in 0..4 {
                    let next = ids.next()?;
                    let mut chain = Batch::new(inside);
                    chain.push(format!("Nível {level}").as_bytes(), Item::dir(next))?;
                    inner.push(chain);
                    inside = next;
                }
                let mut last = Batch::new(inside);
                let size = ByteSize::new(1 << 42);
                last.push(b"fim.mp4", Item::file(size, size))?;
                inner.push(last);
            }
        }
        // As de fora entram antes das de dentro.
        folders.push(batch);
        folders.append(&mut inner);
    }
    builder.add(&root)?;
    for batch in &folders {
        builder.add(batch)?;
    }
    for start in (0..FILES).step_by(4096) {
        let mut batch = Batch::new(large);
        let end = (start + 4096).min(FILES);
        for file in start..end {
            // Embaralha tamanhos, nomes e datas, sem sorteio.
            let mixed = file.wrapping_mul(2_654_435_761);
            let size = ByteSize::new(u64::from(mixed) / 100);
            let date = Timestamp::from_unix(1_600_000_000 + i64::from(mixed >> 5));
            let name = format!("Arquivo {mixed:010}.dat");
            batch.push(name.as_bytes(), Item::file(size, size).with_modified(date))?;
        }
        if end < FILES {
            batch.mark_continues();
        }
        builder.add(&batch)?;
    }
    builder.finish()
}

/// Um retrato com cerca de dois mil itens. `seed` muda os tamanhos.
fn preview(seed: u32) -> Result<Arc<Preview>, TreeError> {
    let mut builder = TreeBuilder::new(b"C:\\")?;
    let ids = builder.dir_ids();
    let mut root = Batch::new(builder.root_dir());
    let mut folders = Vec::new();
    for folder in 0..40 {
        let id = ids.next()?;
        root.push(format!("Pasta {folder:03}").as_bytes(), Item::dir(id))?;
        let mut batch = Batch::new(id);
        for file in 0..48 {
            let size = ByteSize::new(u64::from(20 + (file * 7 + folder * seed) % 30) << 20);
            batch.push(
                format!("Arquivo {file}.mp4").as_bytes(),
                Item::file(size, size),
            )?;
        }
        folders.push(batch);
    }
    builder.add(&root)?;
    for batch in &folders {
        builder.add(batch)?;
    }
    let mut preview = builder.preview(&[ItemPath::root()], 200);
    let outline = builder.outline(&ItemPath::root(), 2_000);
    preview.outline = outline.map(|tree| Outline {
        folder: ItemPath::root(),
        tree: Arc::new(tree),
    });
    Ok(Arc::new(preview))
}

fn main() {
    let chart = if std::env::var("GRAFICO").is_ok_and(|chart| chart == "sunburst") {
        ChartKind::Sunburst
    } else {
        ChartKind::Treemap
    };
    let made = invented(chart == ChartKind::Sunburst)
        .and_then(|tree| Ok((Arc::new(tree), [preview(3)?, preview(11)?])));
    let (tree, previews) = match made {
        Ok(made) => made,
        Err(error) => panic!("{error}"),
    };
    gpui_kit::application().with_assets(Assets).run(move |cx| {
        if let Err(error) = open(tree, previews, chart, cx) {
            panic!("{error}");
        }
    });
}

fn open(
    tree: Arc<Tree>,
    previews: [Arc<Preview>; 2],
    chart: ChartKind,
    cx: &mut App,
) -> gpui_kit::Result<()> {
    gpui_kit::init(cx);
    load_fonts(cx)?;
    bind_keys(cx);
    Design::apply(Look::default(), Library::load(None), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(1600.), px(900.)),
            cx,
        ))),
        ..WindowOptions::default()
    };
    gpui_kit::open_window(options, cx, move |window, cx| {
        let session = cx.new(|_| Session::default());
        session.update(cx, |session, cx| {
            let place = Place {
                path: "C:\\".into(),
                name: "Disco C:".into(),
            };
            let reading = session.start(place, cx);
            session.show_tree(reading, tree, cx);
            session.enter(ItemPath::root().child(LARGE), cx);
        });
        let measure = Measure {
            session: session.clone(),
            phase: 0,
            last: Instant::now(),
            frames: Vec::with_capacity(FRAMES),
            previews,
            reading: None,
        };
        window.on_next_frame(move |window, cx| measure.frame(window, cx));
        let preferences = ExplorePreferences {
            chart,
            ..ExplorePreferences::default()
        };
        cx.new(|cx| Explorer::new(session, preferences, window, cx))
    })
    .detach_and_log_err(cx);
    Ok(())
}
