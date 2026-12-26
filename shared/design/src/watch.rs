//! Aplica mudanças na pasta de temas com a janela aberta.

use crate::{
    Design,
    library::{Library, signature},
};
use gpui_kit::{App, Task};
use std::{path::PathBuf, time::Duration};

/// Intervalo entre uma olhada e outra. Olhar custa uma lista de pasta, bem
/// menos que manter um observador do sistema para uma pasta que quase nunca
/// muda.
const INTERVAL: Duration = Duration::from_secs(1);

/// Observa a pasta enquanto a tarefa devolvida existir.
///
/// Um arquivo com erro não derruba o tema em uso: ele aparece em
/// [`Library::failures`], e o último tema bom continua.
pub fn watch_themes(folder: PathBuf, cx: &App) -> Task<()> {
    cx.spawn(async move |cx| {
        let executor = cx.background_executor().clone();
        let mut known = None;
        loop {
            let (current, library) = executor
                .spawn({
                    let (folder, known) = (folder.clone(), known.clone());
                    async move {
                        let current = signature(Some(&folder));
                        let changed = known.as_ref() != Some(&current);
                        let library = changed.then(|| Library::load(Some(&folder)));
                        (current, library)
                    }
                })
                .await;
            known = Some(current);
            if let Some(library) = library {
                cx.update(|cx| Design::reload(library, cx));
            }
            executor.timer(INTERVAL).await;
        }
    })
}
