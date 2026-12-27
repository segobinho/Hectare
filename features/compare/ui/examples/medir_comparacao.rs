//! Mede os quadros da tela Comparar com duas leituras inventadas de um milhão de
//! arquivos, em que mais de um terço mudou.
//!
//! `cargo run --release -p hectare-snapshot-ui --example medir_comparacao` rola as
//! listas, passa o mouse no gráfico, troca de tela, imita um disco que muda e
//! escreve os tempos no terminal. Deixe a janela na frente e não mexa no mouse. Com
//! um número de 1 a 5 no fim do comando, começa daquela parte.

use gpui_kit::{
    App, AppContext as _, Bounds, Entity, MouseMoveEvent, PlatformInput, ScrollDelta, ScrollEvent,
    TaskExt as _, Window, WindowBounds, WindowOptions, point, px, size,
};
use hectare_core::{Batch, ByteSize, Item, Timestamp, Tree, TreeBuilder, TreeError};
use hectare_design::{Assets, Design, Look, load_fonts};
use hectare_session::{Content, Place, Session};
use hectare_snapshot::{Details, Library, VolumeInfo};
use hectare_snapshot_ui::{Comparer, Links, Shelf, View, bind_keys};
use jiff::tz::TimeZone;
use std::{
    env,
    error::Error,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

const FOLDERS: u32 = 1_000;
const FILES_IN_FOLDER: u32 = 1_000;
const FRAMES: usize = 600;

/// O que a janela faz enquanto os quadros são medidos.
#[derive(Clone, Copy, Debug)]
enum Phase {
    /// Abre a leitura salva e compara.
    Open,
    /// Rola a lista de pastas.
    Folders,
    /// Rola milhares de arquivos por quadro.
    Files,
    /// Passa o mouse pelo gráfico.
    Treemap,
    /// Troca de tela a cada 40 quadros.
    Views,
    /// O disco muda a cada 100 quadros, e tudo é comparado de novo.
    Live,
}

const PHASES: [Phase; 6] = [
    Phase::Open,
    Phase::Folders,
    Phase::Files,
    Phase::Treemap,
    Phase::Views,
    Phase::Live,
];

const VIEWS: [View; 3] = [View::Files, View::Treemap, View::Folders];

struct Measure {
    session: Entity<Session>,
    comparer: Entity<Comparer>,
    /// A árvore que entra na próxima mudança do disco.
    other: Arc<Tree>,
    phase: usize,
    last: Instant,
    frames: Vec<Duration>,
}

impl Measure {
    fn frame(mut self, window: &mut Window, cx: &mut App) {
        self.frames.push(self.last.elapsed());
        self.last = Instant::now();
        if self.frames.len() == FRAMES {
            report(PHASES[self.phase], &mut self.frames);
            self.phase += 1;
            if self.phase == PHASES.len() {
                cx.quit();
                return;
            }
            self.begin(cx);
        }
        let count = self.frames.len();
        match PHASES[self.phase] {
            Phase::Folders => scroll(-30., window, cx),
            Phase::Files => scroll(-40_000., window, cx),
            Phase::Treemap => {
                let position = point(px(40. + (count * 5 % 1500) as f32), px(400.));
                let event = MouseMoveEvent {
                    position,
                    ..Default::default()
                };
                window.dispatch_event(PlatformInput::MouseMove(event), cx);
            }
            Phase::Views if count.is_multiple_of(40) => {
                self.show(VIEWS[count / 40 % VIEWS.len()], cx);
            }
            Phase::Live if count.is_multiple_of(100) => self.change(cx),
            Phase::Open | Phase::Views | Phase::Live => {}
        }
        window.on_next_frame(move |window, cx| self.frame(window, cx));
        window.refresh();
    }

    /// Prepara a tela para uma parte.
    fn begin(&self, cx: &mut App) {
        match PHASES[self.phase] {
            Phase::Files | Phase::Live => self.show(View::Files, cx),
            Phase::Treemap => self.show(View::Treemap, cx),
            Phase::Open | Phase::Folders | Phase::Views => {}
        }
    }

    fn show(&self, view: View, cx: &mut App) {
        self.comparer
            .update(cx, |comparer, cx| comparer.show(view, cx));
    }

    fn change(&mut self, cx: &mut App) {
        let new = self.other.clone();
        self.session.update(cx, |session, cx| {
            if let Content::Ready(old) = session.content() {
                let old = old.clone();
                session.update_tree(&old, new, cx);
                self.other = old;
            }
        });
    }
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

/// `edition` muda mais de um terço dos arquivos: uns somem, uns surgem e outros crescem.
fn invented(edition: u32) -> Result<Tree, TreeError> {
    let mut builder = TreeBuilder::new(b"C:\\")?;
    let ids = builder.dir_ids();
    let mut root = Batch::new(builder.root_dir());
    let mut folders = Vec::new();
    for folder in 0..FOLDERS {
        let id = ids.next()?;
        root.push(format!("Pasta {folder:03}").as_bytes(), Item::dir(id))?;
        let mut batch = Batch::new(id);
        for file in 0..FILES_IN_FOLDER {
            // Embaralha tamanhos e datas, sem sorteio.
            let mixed = (folder * FILES_IN_FOLDER + file).wrapping_mul(2_654_435_761);
            let (prefix, factor) = match mixed / 13 % 8 {
                0 => (edition, 1),
                1 | 2 => (0, u64::from(edition) + 1),
                _ => (0, 1),
            };
            let size = ByteSize::new(u64::from(mixed) / 100 * factor);
            let date = Timestamp::from_unix(1_600_000_000 + i64::from(mixed >> 5));
            let name = format!("Arquivo {prefix}-{file:04}.mp4");
            batch.push(name.as_bytes(), Item::file(size, size).with_modified(date))?;
        }
        folders.push(batch);
    }
    builder.add(&root)?;
    for batch in &folders {
        builder.add(batch)?;
    }
    builder.finish()
}

fn main() -> Result<(), Box<dyn Error>> {
    let folder = tempfile::tempdir()?;
    let library = Library::new(folder.path().to_owned());
    let taken = Timestamp::from_unix(1_700_000_000).ok_or("data inválida")?;
    let details = Details {
        taken,
        volume: VolumeInfo::default(),
    };
    library.add(&invented(0)?, details, &TimeZone::UTC)?;
    let trees = [Arc::new(invented(1)?), Arc::new(invented(2)?)];
    gpui_kit::application().with_assets(Assets).run(move |cx| {
        if let Err(error) = open(library, trees, cx) {
            panic!("{error}");
        }
    });
    Ok(())
}

fn open(library: Library, [now, other]: [Arc<Tree>; 2], cx: &mut App) -> gpui_kit::Result<()> {
    gpui_kit::init(cx);
    load_fonts(cx)?;
    bind_keys(cx);
    Design::apply(Look::default(), hectare_design::Library::load(None), cx);
    let bounds = Bounds::centered(None, size(px(1600.), px(900.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        ..WindowOptions::default()
    };
    let first = env::args().nth(1).and_then(|phase| phase.parse().ok());
    let first = first.unwrap_or(0).min(PHASES.len() - 1);
    gpui_kit::open_window(options, cx, move |window, cx| {
        let session = cx.new(|_| Session::default());
        session.update(cx, |session, cx| {
            let place = Place {
                path: "C:\\".into(),
                name: "Disco C:".into(),
            };
            let reading = session.start(place, cx);
            session.show_tree(reading, now, cx);
        });
        let links = Links {
            library: Some(library),
            volume: |_| None,
            name: |path| path.display().to_string().into(),
            date: Rc::new(|_| Timestamp::now()),
        };
        let shelf = cx.new(|cx| Shelf::new(links, cx));
        let comparer = cx.new(|cx| Comparer::new(session.clone(), shelf, window, cx));
        comparer.update(cx, |comparer, cx| comparer.set_shown(true, cx));
        let measure = Measure {
            session,
            comparer: comparer.clone(),
            other,
            phase: first,
            last: Instant::now(),
            frames: Vec::with_capacity(FRAMES),
        };
        measure.begin(cx);
        window.on_next_frame(move |window, cx| measure.frame(window, cx));
        comparer
    })
    .detach_and_log_err(cx);
    Ok(())
}
