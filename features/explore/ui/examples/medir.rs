//! Mede os quadros da tabela com uma pasta de um milhão de arquivos inventados.
//!
//! `cargo run --release -p hectare-explore-ui --example medir` rola a tabela,
//! troca a ordem e escreve os tempos no terminal. Deixe a janela visível e não
//! mexa no mouse.

use gpui_kit::{
    App, AppContext as _, Bounds, Entity, PlatformInput, ScrollDelta, ScrollEvent, TaskExt as _,
    Window, WindowBounds, WindowOptions, point, px, size,
};
use hectare_core::{Batch, ByteSize, Item, SortKey, Timestamp, Tree, TreeBuilder, TreeError};
use hectare_design::{Assets, Design, Library, Look, load_fonts};
use hectare_explore_ui::{FileTable, bind_keys};
use hectare_session::{Place, Session};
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
}

const PHASES: [Phase; 3] = [Phase::Scroll, Phase::Jump, Phase::Sort];

struct Measure {
    session: Entity<Session>,
    phase: usize,
    last: Instant,
    frames: Vec<Duration>,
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
            Phase::Sort => {}
        }
        window.on_next_frame(move |window, cx| self.frame(window, cx));
        window.refresh();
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

fn flat() -> Result<Tree, TreeError> {
    let mut builder = TreeBuilder::new(b"C:\\")?;
    for start in (0..FILES).step_by(4096) {
        let mut batch = Batch::new(builder.root_dir());
        let end = (start + 4096).min(FILES);
        for file in start..end {
            // Embaralha tamanhos, nomes e datas, sem sorteio.
            let mixed = file.wrapping_mul(2_654_435_761);
            let size = ByteSize::new(u64::from(mixed) * 3);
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

fn main() {
    let tree = match flat() {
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
        });
        let measure = Measure {
            session: session.clone(),
            phase: 0,
            last: Instant::now(),
            frames: Vec::with_capacity(FRAMES),
        };
        window.on_next_frame(move |window, cx| measure.frame(window, cx));
        cx.new(|cx| FileTable::new(session, window, cx))
    })
    .detach_and_log_err(cx);
    Ok(())
}
