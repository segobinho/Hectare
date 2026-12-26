//! Mede os quadros da tela de busca com um milhão de resultados inventados.
//!
//! `cargo run --release -p hectare-analyze-ui --example medir_busca` digita e apaga um
//! nome, rola os resultados, troca de tela e escreve os tempos no terminal.
//! Deixe a janela visível e não mexa no mouse.

use gpui_kit::{
    App, AppContext as _, Bounds, Entity, Keystroke, PlatformInput, ScrollDelta, ScrollEvent,
    TaskExt as _, Window, WindowBounds, WindowOptions, point, px, size,
};
use hectare_analyze_ui::{AnalyzeTab, Analyzer, bind_keys};
use hectare_core::{Batch, ByteSize, Item, Timestamp, Tree, TreeBuilder, TreeError};
use hectare_design::{Assets, Design, Library, Look, load_fonts};
use hectare_session::{Place, Session};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const FOLDERS: u32 = 1_000;
const FILES_IN_FOLDER: u32 = 1_000;
const FRAMES: usize = 600;

/// O que a janela faz enquanto os quadros são medidos.
#[derive(Clone, Copy, Debug)]
enum Phase {
    /// Nada foi calculado ainda. Serve para comparar a memória.
    Before,
    /// Todos os resultados na tela, sem mexer.
    Results,
    /// Digita e apaga, uma tecla a cada quatro quadros.
    Type,
    /// Rola algumas linhas por quadro.
    Scroll,
    /// Rola milhares de linhas por quadro, e nenhuma se repete.
    Jump,
    /// Passa por todas as telas.
    Tabs,
}

const PHASES: [Phase; 6] = [
    Phase::Before,
    Phase::Results,
    Phase::Type,
    Phase::Scroll,
    Phase::Jump,
    Phase::Tabs,
];

const TABS: [AnalyzeTab; 4] = [
    AnalyzeTab::Largest,
    AnalyzeTab::Kinds,
    AnalyzeTab::Ages,
    AnalyzeTab::Search,
];

/// As teclas da fase [`Phase::Type`], que se repetem.
const KEYS: [&str; 8] = [
    "p",
    "r",
    "a",
    "i",
    "backspace",
    "backspace",
    "backspace",
    "backspace",
];

struct Measure {
    analyzer: Entity<Analyzer>,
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
            if matches!(PHASES[self.phase], Phase::Results) {
                self.show(AnalyzeTab::Search, window, cx);
            }
        }
        let count = self.frames.len();
        match PHASES[self.phase] {
            Phase::Type if count.is_multiple_of(4) => {
                if let Ok(key) = Keystroke::parse(KEYS[count / 4 % KEYS.len()]) {
                    window.dispatch_keystroke(key, cx);
                }
            }
            Phase::Scroll => scroll(-90., window, cx),
            Phase::Jump => scroll(-40_000., window, cx),
            Phase::Tabs if count.is_multiple_of(20) => {
                self.show(TABS[count / 20 % TABS.len()], window, cx);
            }
            Phase::Before | Phase::Results | Phase::Type | Phase::Tabs => {}
        }
        window.on_next_frame(move |window, cx| self.frame(window, cx));
        window.refresh();
    }

    fn show(&self, tab: AnalyzeTab, window: &mut Window, cx: &mut App) {
        self.analyzer
            .update(cx, |analyzer, cx| analyzer.show(tab, window, cx));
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

fn invented() -> Result<Tree, TreeError> {
    const NAMES: [&str; 4] = ["Praia", "Relatório", "Gravação", "Cópia de projeto"];
    const KINDS: [&str; 8] = ["mp4", "jpg", "mp3", "pdf", "zip", "exe", "rs", "dat"];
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
            let size = ByteSize::new(u64::from(mixed) / 100);
            let date = Timestamp::from_unix(1_600_000_000 + i64::from(mixed >> 5));
            let (name, kind) = (NAMES[mixed as usize % 4], KINDS[mixed as usize / 7 % 8]);
            let name = format!("{name} {file:04}.{kind}");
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

fn main() {
    let tree = match invented() {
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
    let bounds = Bounds::centered(None, size(px(1600.), px(900.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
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
        let analyzer = cx.new(|cx| Analyzer::new(session, window, cx));
        let measure = Measure {
            analyzer: analyzer.clone(),
            phase: 0,
            last: Instant::now(),
            frames: Vec::with_capacity(FRAMES),
        };
        window.on_next_frame(move |window, cx| measure.frame(window, cx));
        analyzer
    })
    .detach_and_log_err(cx);
    Ok(())
}
