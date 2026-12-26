//! Contas em segundo plano que podem ser abandonadas.

use gpui_kit::{AppContext as _, Context, Task};
use hectare_analyze::Cancel;

#[cfg(test)]
mod tests;

/// Uma conta em andamento. Soltar este valor cancela a conta.
pub(crate) struct Work {
    cancel: Cancel,
    _task: Task<()>,
}

impl Drop for Work {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

impl Work {
    /// Faz `work` fora da thread da tela e entrega o resultado a `done`. Uma
    /// conta cancelada não entrega nada.
    pub(crate) fn start<View: 'static, Output: Send + 'static>(
        work: impl FnOnce(&Cancel) -> Option<Output> + Send + 'static,
        done: impl FnOnce(&mut View, Output, &mut Context<'_, View>) + 'static,
        cx: &Context<'_, View>,
    ) -> Self {
        let cancel = Cancel::default();
        let output = cx.background_spawn({
            let cancel = cancel.clone();
            async move { work(&cancel) }
        });
        let task = cx.spawn(async move |this, cx| {
            if let Some(output) = output.await {
                // Só falha se a janela já fechou.
                let _ = this.update(cx, |this, cx| done(this, output, cx));
            }
        });
        Self {
            cancel,
            _task: task,
        }
    }
}
