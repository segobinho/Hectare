//! O gráfico pelo teclado.

use super::Charts;
use gpui_kit::Context;
use hectare_viz::Key;

impl Charts {
    /// Passa para o item vizinho na mesma pasta. Sem seleção, começa no maior.
    pub(super) fn step(&self, forward: bool, cx: &mut Context<'_, Self>) {
        let next = self.drawing(cx).and_then(|drawing| {
            let position = self.selected.unwrap_or(0);
            let folder = drawing.around(position).unwrap_or(0);
            let mut items = drawing.inside(folder);
            items.retain(|key| matches!(key, Key::Item(_)));
            let current = drawing.mark(position)?.key;
            let next = match items.iter().position(|key| *key == current) {
                Some(index) if forward => (index + 1).min(items.len() - 1),
                Some(index) => index.saturating_sub(1),
                None => 0,
            };
            items.get(next).copied()
        });
        if next.is_some() {
            self.select(next, cx);
        }
    }

    /// Passa para o maior item dentro da pasta selecionada.
    pub(super) fn go_inside(&self, cx: &mut Context<'_, Self>) {
        let first = self.drawing(cx).and_then(|drawing| {
            let inside = drawing.inside(self.selected.unwrap_or(0));
            inside.into_iter().find(|key| matches!(key, Key::Item(_)))
        });
        if first.is_some() {
            self.select(first, cx);
        }
    }

    /// Passa para a pasta que contém o item selecionado.
    pub(super) fn go_outside(&self, cx: &mut Context<'_, Self>) {
        let folder = self.drawing(cx).and_then(|drawing| {
            let folder = drawing.around(self.selected?)?;
            (folder > 0).then(|| drawing.mark(folder)).flatten()
        });
        if let Some(folder) = folder {
            self.select(Some(folder.key), cx);
        }
    }

    pub(super) fn enter_selected(&self, cx: &mut Context<'_, Self>) {
        let key = self.selected.and_then(|position| {
            let drawing = self.drawing(cx)?;
            Some(drawing.mark(position)?.key)
        });
        if let Some(key) = key {
            self.enter(key, cx);
        }
    }
}
