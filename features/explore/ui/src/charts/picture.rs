//! O gráfico pintado e a passagem de um para o outro.
//!
//! Fica em uma entidade própria para que o contorno que segue o mouse não
//! pinte tudo de novo.

use super::{
    drawing::{Drawing, Shapes},
    paint::{self, Passage},
};
use gpui_kit::{App, Context, IntoElement, Render, Styled as _, Window, canvas};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// Duração da passagem.
const DURATION: Duration = Duration::from_millis(200);

#[derive(Default)]
pub(super) struct Picture {
    drawing: Option<Arc<Drawing>>,
    leaving: Option<Leaving>,
}

/// O gráfico que está saindo.
struct Leaving {
    drawing: Arc<Drawing>,
    /// Conta a partir do primeiro quadro pintado.
    start: Option<Instant>,
}

impl Picture {
    pub fn drawing(&self) -> Option<&Arc<Drawing>> {
        self.drawing.as_ref()
    }

    pub const fn is_moving(&self) -> bool {
        self.leaving.is_some()
    }

    pub fn show(&mut self, drawing: Option<Arc<Drawing>>, cx: &mut Context<'_, Self>) {
        let old = std::mem::replace(&mut self.drawing, drawing);
        // Entrar em uma pasta também tira a faixa do disco, e o mesmo gráfico
        // chega de novo em outro tamanho. A passagem continua até ele.
        let is_same_step = matches!((&old, &self.drawing), (Some(old), Some(new))
            if Arc::ptr_eq(&old.tree, &new.tree) && old.request.folder == new.request.folder);
        if is_same_step
            && let Some(new) = &self.drawing
            && self
                .leaving
                .as_ref()
                .is_some_and(|leaving| can_move(&leaving.drawing, new))
        {
            cx.notify();
            return;
        }
        self.leaving = old
            .filter(|old| {
                let new = self.drawing.as_ref();
                new.is_some_and(|new| can_move(old, new)) && !cx.reduce_motion()
            })
            .map(|drawing| Leaving {
                drawing,
                start: None,
            });
        cx.notify();
    }

    /// Quanto da passagem já foi, de 0 a 1. Começa rápido e termina devagar.
    fn progress(&mut self, cx: &App) -> Option<f32> {
        let leaving = self.leaving.as_mut()?;
        let now = cx.background_executor().now();
        let start = *leaving.start.get_or_insert(now);
        let part = (now - start).as_secs_f32() / DURATION.as_secs_f32();
        if part >= 1. {
            self.leaving = None;
            return None;
        }
        Some(1. - (1. - part).powi(3))
    }
}

/// Só a troca de pasta tem passagem. Fora dela, as formas não teriam par.
fn can_move(old: &Drawing, new: &Drawing) -> bool {
    let same_kind = matches!(
        (&*old.shapes, &*new.shapes),
        (Shapes::Treemap(_), Shapes::Treemap(_)) | (Shapes::Sunburst(_), Shapes::Sunburst(_))
    );
    same_kind && Arc::ptr_eq(&old.tree, &new.tree) && old.request.folder != new.request.folder
}

impl Render for Picture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let was_moving = self.is_moving();
        let progress = self.progress(cx);
        if progress.is_some() {
            window.request_animation_frame();
        } else if was_moving {
            // Os contornos voltam no quadro seguinte.
            let this = cx.entity();
            window.defer(cx, move |_, cx| this.update(cx, |_, cx| cx.notify()));
        }
        let drawing = self.drawing.clone();
        let leaving = self.leaving.as_ref().map(|leaving| leaving.drawing.clone());
        canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                let Some(drawing) = drawing else {
                    return;
                };
                let passage = leaving.as_deref().zip(progress);
                let passage = passage.map(|(from, progress)| Passage { from, progress });
                paint::chart(&drawing, passage, bounds, window, cx);
            },
        )
        .size_full()
    }
}
