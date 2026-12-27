//! A tela inteira: tabela, divisória e gráfico.

use crate::{actions::SCREEN, disk_strip::disk_strip, menu::item_menu, table::FileTable};
use gpui_kit::{
    App, AppContext as _, Context, CursorStyle, Div, DragMoveEvent, Empty, Entity, EventEmitter,
    FocusHandle, Focusable, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    ParentElement as _, Pixels, Render, Role, StatefulInteractiveElement as _, Styled as _,
    Subscription, Task, TestSupportExt as _, Window,
    component::{h_flex, v_flex},
    div,
};
use hectare_charts::{ChartKind, Charts, Coloring};
use hectare_design::{ActiveDesign as _, Space, components::segmented};
use hectare_session::Session;
use rust_i18n::t;
use serde::{Deserialize, Serialize};
use std::{rc::Rc, time::Duration};

#[cfg(test)]
mod tests;

/// Larguras em pixels, no tamanho normal da letra. Crescem junto com ela.
const TABLE: u16 = 372;
const LEAST_TABLE: f32 = 240.;
const LEAST_CHART: f32 = 280.;

/// Sem novidade por este tempo, o arraste da divisória terminou.
const PAUSE: Duration = Duration::from_millis(300);

/// O que a tela lembra de uma vez para outra.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExplorePreferences {
    /// Gráfico escolhido.
    pub chart: ChartKind,
    /// O que a cor mostra.
    pub coloring: Coloring,
    /// Largura da tabela, em pixels, no tamanho normal da letra.
    pub table_width: u16,
}

impl Default for ExplorePreferences {
    fn default() -> Self {
        Self {
            chart: ChartKind::default(),
            coloring: Coloring::default(),
            table_width: TABLE,
        }
    }
}

/// A pessoa mudou as [`ExplorePreferences`].
#[derive(Clone, Copy, Debug)]
pub struct PreferencesChanged;

/// Tela de exploração.
pub struct Explorer {
    session: Entity<Session>,
    table: Entity<FileTable>,
    charts: Entity<Charts>,
    table_width: u16,
    /// Espera antes de avisar que a largura mudou.
    telling: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<PreferencesChanged> for Explorer {}

/// A divisória sendo arrastada.
struct DraggedDivider;

impl Explorer {
    /// Cria a tela ligada ao que está aberto.
    pub fn new(
        session: Entity<Session>,
        preferences: ExplorePreferences,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let width = current_width(preferences.table_width, window, cx);
        let table = cx.new(|cx| FileTable::new(session.clone(), width, window, cx));
        let charts = cx.new(|cx| {
            let ExplorePreferences {
                chart, coloring, ..
            } = preferences;
            Charts::new(session.clone(), chart, coloring, Rc::new(item_menu), cx)
        });
        let subscriptions = [
            cx.observe(&session, |_, _, cx| cx.notify()),
            // A legenda acompanha o gráfico.
            cx.observe(&charts, |_, _, cx| cx.notify()),
        ];
        Self {
            session,
            table,
            charts,
            table_width: preferences.table_width,
            telling: None,
            _subscriptions: subscriptions,
        }
    }

    /// As escolhas atuais.
    pub fn preferences(&self, cx: &App) -> ExplorePreferences {
        let charts = self.charts.read(cx);
        ExplorePreferences {
            chart: charts.kind(),
            coloring: charts.coloring(),
            table_width: self.table_width,
        }
    }

    fn show(&self, kind: ChartKind, coloring: Coloring, cx: &mut Context<'_, Self>) {
        self.charts
            .update(cx, |charts, cx| charts.show(kind, coloring, cx));
        cx.emit(PreferencesChanged);
        cx.notify();
    }

    fn drag(&mut self, event: &DragMoveEvent<DraggedDivider>, cx: &mut Context<'_, Self>) {
        let width = event.event.position.x - event.bounds.left();
        let zoom = zoom(cx);
        let available = f32::from(event.bounds.size.width) / zoom;
        let width = table_width(f32::from(width) / zoom, available);
        self.set_width(width.round() as u16, cx);
    }

    fn set_width(&mut self, width: u16, cx: &mut Context<'_, Self>) {
        if width != self.table_width {
            self.table_width = width;
            // Quem recebe o aviso grava um arquivo. Durante o arraste, seriam
            // dezenas de gravações.
            self.telling = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(PAUSE).await;
                let _ = this.update(cx, |_, cx| cx.emit(PreferencesChanged));
            }));
            cx.notify();
        }
    }

    /// Linha entre a tabela e o gráfico. A área que aceita o mouse é mais larga
    /// do que ela.
    fn divider(&self, left: Pixels, cx: &mut Context<'_, Self>) -> impl IntoElement + use<> {
        let grip = cx.design().space(Space::Small);
        let line = cx.design().colors.divider;
        let hover = cx.design().colors.border;
        h_flex()
            .id("divider")
            .test_support()
            .role(Role::Splitter)
            .aria_label(t!("divider"))
            .group("divider")
            .absolute()
            .top_0()
            .bottom_0()
            .left(left - grip / 2.)
            .w(grip)
            .justify_center()
            .cursor(CursorStyle::ResizeLeftRight)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    if event.click_count == 2 {
                        this.set_width(TABLE, cx);
                    }
                }),
            )
            .on_drag(DraggedDivider, |_, _, _, cx| cx.new(|_| Empty))
            .child(
                div()
                    .h_full()
                    .border_l_1()
                    .border_color(line)
                    .group_hover("divider", move |this| this.border_color(hover)),
            )
    }

    fn chart_pane(&self, cx: &App) -> Div {
        let design = cx.design();
        let space = design.space(Space::Medium);
        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .p(space)
            .gap(space)
            .children(disk_strip(self.session.read(cx), cx))
            .child(div().flex_1().min_h_0().w_full().child(self.charts.clone()))
            .child(self.charts.read(cx).legend(cx))
    }
}

/// Largura da tabela que cabe em `available`, sem espremer nenhum dos lados.
fn table_width(wanted: f32, available: f32) -> f32 {
    let most = (available - LEAST_CHART).max(LEAST_TABLE.min(available / 2.));
    wanted.clamp(LEAST_TABLE.min(most), most)
}

fn zoom(cx: &App) -> f32 {
    f32::from(cx.design().look.zoom.percent()) / 100.
}

/// Largura da tabela na janela. A tela ocupa a largura inteira dela.
fn current_width(wanted: u16, window: &Window, cx: &App) -> Pixels {
    let zoom = zoom(cx);
    let available = f32::from(window.viewport_size().width) / zoom;
    Pixels::from((table_width(f32::from(wanted), available) * zoom).round())
}

/// Escolha da cor e do gráfico, para a linha das abas.
pub fn chart_controls(explorer: &Entity<Explorer>, cx: &App) -> Div {
    let charts = explorer.read(cx).charts.read(cx);
    let (kind, coloring) = (charts.kind(), charts.coloring());
    let colorings = [
        (Coloring::Kind, "color-kind", t!("color.kind")),
        (Coloring::Age, "color-age", t!("color.age")),
        (Coloring::Depth, "color-depth", t!("color.depth")),
    ]
    .map(|(value, id, label)| (value, id.into(), label.into()));
    let kinds = [
        (
            ChartKind::Treemap,
            "chart-treemap",
            ChartKind::Treemap.label(),
        ),
        (
            ChartKind::Sunburst,
            "chart-sunburst",
            ChartKind::Sunburst.label(),
        ),
    ]
    .map(|(value, id, label)| (value, id.into(), label));
    let choose_color = {
        let explorer = explorer.clone();
        move |coloring, _: &mut Window, cx: &mut App| {
            explorer.update(cx, |explorer, cx| explorer.show(kind, coloring, cx));
        }
    };
    let choose_kind = {
        let explorer = explorer.clone();
        move |kind, _: &mut Window, cx: &mut App| {
            explorer.update(cx, |explorer, cx| explorer.show(kind, coloring, cx));
        }
    };
    h_flex()
        .flex_shrink_0()
        .gap(cx.design().space(Space::Medium))
        .child(segmented(colorings, coloring, choose_color, cx))
        .child(segmented(kinds, kind, choose_kind, cx))
}

impl Focusable for Explorer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.table.focus_handle(cx)
    }
}

impl Render for Explorer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let width = current_width(self.table_width, window, cx);
        h_flex()
            .id("explorer")
            .key_context(SCREEN)
            .relative()
            .size_full()
            .items_start()
            .on_drag_move(cx.listener(|this, event, _, cx| this.drag(event, cx)))
            .child(
                div()
                    .flex_shrink_0()
                    .w(width)
                    .h_full()
                    .child(self.table.clone()),
            )
            .child(self.chart_pane(cx))
            .child(self.divider(width, cx))
    }
}
