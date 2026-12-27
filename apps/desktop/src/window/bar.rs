//! Barra do topo: nome do programa, lugar aberto e ações.

use super::{Main, Page};
use gpui_kit::{
    App, Context, FontWeight, IntoElement as _, ParentElement as _, SharedString, Styled as _,
    Window,
    assets::IconName,
    component::{Disableable as _, Icon, TitleBar, button::Button, h_flex},
    div, img,
};
use hectare_design::{
    ActiveDesign as _, LOGO, Part, Space, TextSize,
    components::{BarButton, bar_button, bar_icon_button},
};
use hectare_explore_ui::breadcrumb;
use hectare_scan_ui::following_badge;
use rust_i18n::t;

impl Main {
    pub(super) fn bar(&self, cx: &mut Context<'_, Self>) -> TitleBar {
        let design = cx.design();
        let colors = design.colors;
        let is_dated = self.session.read(cx).taken().is_some();
        let place = match self.page {
            Page::Home => None,
            Page::Settings => Some(
                div()
                    .child(t!("settings.title").into_owned())
                    .into_any_element(),
            ),
            Page::Cleanup => Some(
                div()
                    .child(t!("cleanup.title").into_owned())
                    .into_any_element(),
            ),
            Page::Saved => Some(
                div()
                    .child(t!("saved.title").into_owned())
                    .into_any_element(),
            ),
            Page::Explore | Page::Analyze | Page::Issues | Page::Compare => {
                let this = cx.weak_entity();
                let go_home = move |window: &mut Window, cx: &mut App| {
                    // Só falha se a janela já fechou.
                    let _ = this.update(cx, |this, cx| this.show(Page::Home, window, cx));
                };
                Some(breadcrumb(&self.session, go_home, cx).into_any_element())
            }
        };
        TitleBar::new()
            .h(design.part(Part::Bar))
            .bg(colors.bar)
            .border_color(colors.bar_border)
            .text_color(colors.bar_text)
            .child(
                // A barra pronta cresce com o conteúdo e tiraria os botões da
                // janela da tela. Sem largura própria, quem encolhe é o caminho.
                h_flex()
                    .h_full()
                    .flex_1()
                    .w_0()
                    .min_w_0()
                    .gap(design.space(Space::Medium))
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .gap(design.space(Space::Small))
                            .text_size(design.text(TextSize::Brand))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(img(LOGO).size(design.part(Part::Logo)))
                            .child(crate::NAME),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(design.text(TextSize::Body))
                            .children(place),
                    )
                    .children(self.search_field(cx))
                    .children(
                        (self.is_place_page() && !is_dated)
                            .then(|| following_badge(&self.reader, cx))
                            .flatten(),
                    )
                    .children(self.bar_action(cx))
                    .child(self.settings_button(cx)),
            )
    }

    fn settings_button(&self, cx: &mut Context<'_, Self>) -> Button {
        let label = t!("settings.title");
        bar_icon_button("open-settings", IconName::Settings, label, cx)
            .on_click(cx.listener(|this, _, window, cx| this.show(Page::Settings, window, cx)))
    }

    /// Parece um campo, mas abre a tela de busca, onde estão os filtros.
    fn search_field(&self, cx: &mut Context<'_, Self>) -> Option<Button> {
        if !matches!(self.page, Page::Explore | Page::Compare) {
            return None;
        }
        let design = cx.design();
        let label = div()
            .w_full()
            .text_color(design.colors.bar_muted)
            .child(t!("bar.search").into_owned());
        let field = bar_button("search-field", BarButton::Outlined, cx)
            .w(design.part(Part::BarField))
            .flex_shrink_0()
            .font_weight(FontWeight::NORMAL)
            .accessibility_label(t!("bar.search"))
            .child(label)
            .disabled(!self.can_analyze(cx))
            .on_click(cx.listener(|this, _, window, cx| this.search(window, cx)));
        Some(field)
    }

    /// Ação da barra que depende da tela.
    fn bar_action(&self, cx: &mut Context<'_, Self>) -> Option<Button> {
        let back = |label: SharedString, cx: &App| {
            bar_button("back", BarButton::Outlined, cx)
                .icon(Icon::new(IconName::ArrowLeft))
                .label(label)
        };
        let reader = self.reader.read(cx);
        let action = match self.page {
            Page::Saved => back(t!("saved.back").into(), cx)
                .on_click(cx.listener(|this, _, window, cx| this.go_back(window, cx))),
            Page::Settings => back(t!("settings.back").into(), cx)
                .on_click(cx.listener(|this, _, window, cx| this.go_back(window, cx))),
            Page::Cleanup if !self.cleaner.read(cx).can_leave() => return None,
            Page::Cleanup => back(t!("cleanup.back").into(), cx)
                .on_click(cx.listener(|this, _, window, cx| this.go_back(window, cx))),
            Page::Home => {
                let place = self.session.read(cx).place()?;
                back(place.name.clone(), cx)
                    .accessibility_label(t!("bar.back_to", name = place.name))
                    .on_click(
                        cx.listener(|this, _, window, cx| this.show(Page::Explore, window, cx)),
                    )
            }
            _ if reader.is_reading() => bar_button("cancel", BarButton::Outlined, cx)
                .icon(Icon::new(IconName::CircleX))
                .label(t!("bar.cancel"))
                .disabled(reader.is_cancelling())
                .on_click(cx.listener(|this, _, _, cx| this.cancel(cx))),
            // A faixa da leitura salva tem o "Ler agora".
            _ if self.session.read(cx).taken().is_some() => return None,
            Page::Explore | Page::Analyze | Page::Issues | Page::Compare => {
                bar_button("read-again", BarButton::Plain, cx)
                    .icon(Icon::new(IconName::RefreshCw))
                    .label(t!("bar.read_again"))
                    .on_click(cx.listener(|this, _, _, cx| this.read_again(cx)))
            }
        };
        Some(action)
    }
}
