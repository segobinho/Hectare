//! Hectare com janela.

// Sem isto, o Windows abriria um terminal junto com a janela.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod animations;
mod folders;
mod preferences;
mod settings;
mod window;

use crate::preferences::Store;
use gpui_kit::{
    App, AppContext as _, Bounds, Result, WindowBounds, WindowOptions, component::TitleBar,
};
use hectare_design::{Assets, Design, Library, load_fonts, window_size};
use hectare_snapshot::Library as Readings;
use std::process::ExitCode;

rust_i18n::i18n!("locales", fallback = "en");

/// Nome do programa. É igual em todos os idiomas.
const NAME: &str = "Hectare";

fn main() -> ExitCode {
    // O Windows abre este mesmo programa, como administrador, para a leitura
    // rápida. Nesse caso não há janela.
    if let Some(code) = hectare_scan::run_helper() {
        return code;
    }
    gpui_kit::application().with_assets(Assets).run(|cx| {
        if let Err(error) = open(cx) {
            eprintln!("{error:#}");
            cx.quit();
        }
    });
    ExitCode::SUCCESS
}

fn open(cx: &mut App) -> Result<()> {
    gpui_kit::init(cx);
    load_fonts(cx)?;
    window::bind_keys(cx);
    cx.set_reduce_motion(!animations::are_on_in_system());
    let store = Store::open(folders::config());
    let themes = store.themes_folder();
    Design::apply(
        store.preferences().look.clone(),
        Library::load(themes.as_deref()),
        cx,
    );
    let (initial, smallest) = window_size();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, initial, cx))),
        window_min_size: Some(smallest),
        ..TitleBar::window_options()
    };
    let opened = gpui_kit::open_window(options, cx, move |window, cx| {
        window.set_window_title(NAME);
        cx.new(|cx| window::Main::new(store, Readings::standard(), window, cx))
    });
    cx.spawn(async move |cx| {
        if let Err(error) = opened.await {
            eprintln!("{error:#}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
    Ok(())
}
