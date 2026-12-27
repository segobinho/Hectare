//! Treemap e sunburst da pasta aberta.

use crate::actions::{CONTEXT, SelectInside, SelectNext, SelectOutside, SelectPrevious};
pub use drawing::Differences;
use drawing::{Area, Drawing, Request};
use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Bounds, Context, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, ParentElement as _, Pixels,
    Point, Render, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled as _, Subscription, Task, TestSupportExt as _, Window,
    assets::IconName,
    canvas,
    component::menu::{ContextMenuExt as _, PopupMenu},
    div,
    prelude::FluentBuilder as _,
};
use hectare_core::ItemPath;
use hectare_design::{ActiveDesign as _, Design, Part, components::empty_state};
use hectare_session::{Content, CopyPath, Deselect, EnterFolder, LeaveFolder, Session, copy_path};
use hectare_viz::Key;
use picture::Picture;
use rust_i18n::t;
use serde::{Deserialize, Serialize};
use std::{
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};
use tooltip::Tip;

mod drawing;
mod keyboard;
mod legend;
mod paint;
mod picture;
mod tooltip;

#[cfg(test)]
mod tests;

/// Menor intervalo entre dois gráficos durante a leitura.
const LIVE_INTERVAL: Duration = Duration::from_millis(250);

/// Desenho escolhido.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChartKind {
    /// Retângulos dentro de retângulos.
    #[default]
    Treemap,
    /// Anéis, um por nível de pasta.
    Sunburst,
}

/// O que a cor mostra.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Coloring {
    /// Tipo de arquivo.
    #[default]
    Kind,
    /// Tempo desde a última mudança.
    Age,
    /// Nível de pasta.
    Depth,
}

impl ChartKind {
    /// Nome do gráfico.
    #[must_use]
    pub fn label(self) -> SharedString {
        match self {
            Self::Treemap => t!("chart.treemap"),
            Self::Sunburst => t!("chart.sunburst"),
        }
        .into()
    }
}

/// Põe no menu do botão direito o que dá para fazer com um item. O último valor
/// diz se dá para entrar nele.
pub type ItemMenu = Rc<dyn Fn(PopupMenu, &Entity<Session>, ItemPath, bool, &App) -> PopupMenu>;

/// O gráfico da pasta aberta. Acompanha a [`Session`] e altera a seleção e a
/// pasta por meio dela.
pub struct Charts {
    session: Entity<Session>,
    kind: ChartKind,
    coloring: Coloring,
    differences: Option<Differences>,
    menu: ItemMenu,
    picture: Entity<Picture>,
    /// Cálculo em andamento, ou a espera até o próximo.
    working: Option<Task<()>>,
    /// Quando o último gráfico da leitura ficou pronto.
    last_live: Option<Instant>,
    bounds: Bounds<Pixels>,
    selected: Option<usize>,
    hovered: Option<usize>,
    pointer: Point<Pixels>,
    focus: FocusHandle,
    _subscriptions: [Subscription; 3],
}

impl Charts {
    /// Cria o gráfico ligado ao que está aberto.
    pub fn new(
        session: Entity<Session>,
        kind: ChartKind,
        coloring: Coloring,
        menu: ItemMenu,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let picture = cx.new(|_| Picture::default());
        let subscriptions = [
            cx.observe(&session, |this, _, cx| {
                this.find_selection(cx);
                this.refresh(cx);
                cx.notify();
            }),
            cx.observe(&picture, |_, _, cx| cx.notify()),
            // O tamanho da letra muda a altura das faixas.
            cx.observe_global::<Design>(|this, cx| {
                this.refresh(cx);
                cx.notify();
            }),
        ];
        Self {
            session,
            kind,
            coloring,
            differences: None,
            menu,
            picture,
            working: None,
            last_live: None,
            bounds: Bounds::default(),
            selected: None,
            hovered: None,
            pointer: Point::default(),
            focus: cx.focus_handle().tab_stop(true),
            _subscriptions: subscriptions,
        }
    }

    /// Desenho escolhido.
    #[must_use]
    pub const fn kind(&self) -> ChartKind {
        self.kind
    }

    /// O que a cor mostra.
    #[must_use]
    pub const fn coloring(&self) -> Coloring {
        self.coloring
    }

    /// Troca o desenho e a cor.
    pub fn show(&mut self, kind: ChartKind, coloring: Coloring, cx: &mut Context<'_, Self>) {
        (self.kind, self.coloring) = (kind, coloring);
        self.refresh(cx);
        cx.notify();
    }

    /// Mostra o que mudou em cada item, ou volta a mostrar a cor escolhida. As
    /// diferenças são da árvore que está aberta.
    pub fn show_differences(
        &mut self,
        differences: Option<Differences>,
        cx: &mut Context<'_, Self>,
    ) {
        self.differences = differences;
        self.refresh(cx);
        cx.notify();
    }

    fn drawing<'a>(&self, cx: &'a App) -> Option<&'a Arc<Drawing>> {
        self.picture.read(cx).drawing()
    }

    fn request(&self, cx: &App) -> Request {
        let session = self.session.read(cx);
        let size = self.bounds.size;
        Request {
            content: session.content().clone(),
            folder: session.folder().clone(),
            kind: self.kind,
            coloring: self.coloring,
            differences: self.differences.clone(),
            area: Area {
                width: size.width.into(),
                height: size.height.into(),
                label: cx.design().part(Part::Label).into(),
            },
        }
    }

    /// Calcula o gráfico de novo se o que está aberto mudou.
    ///
    /// Há um cálculo por vez. Se algo muda no meio, outro começa em seguida.
    /// Cancelar o primeiro deixaria a tela sem gráfico enquanto a janela é
    /// redimensionada.
    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        if self.working.is_some() || self.bounds.size.width == Pixels::ZERO {
            return;
        }
        let request = self.request(cx);
        if matches!(request.content, Content::Empty) {
            self.last_live = None;
            self.show_drawing(None, cx);
            return;
        }
        let previous = self.drawing(cx).cloned();
        if previous
            .as_ref()
            .is_some_and(|previous| previous.request.is_same(&request))
        {
            return;
        }
        if let Some(wait) = self.time_to_wait(&request, previous.as_deref(), cx) {
            self.working = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |this, cx| {
                    this.working = None;
                    this.refresh(cx);
                });
            }));
            return;
        }
        let is_live = matches!(request.content, Content::Live(_));
        let work = cx.background_spawn({
            let request = request.clone();
            async move { Drawing::build(request, previous.as_deref()) }
        });
        self.working = Some(cx.spawn(async move |this, cx| {
            let drawing = work.await;
            // Só falha se a janela já fechou.
            let _ = this.update(cx, |this, cx| {
                this.working = None;
                this.last_live = is_live.then(|| cx.background_executor().now());
                let is_pending = is_live && drawing.is_none();
                if !is_pending {
                    this.show_drawing(drawing, cx);
                }
                // O que chegou no meio do cálculo.
                if !this.request(cx).is_same(&request) {
                    this.refresh(cx);
                }
            });
        }));
    }

    /// Quanto falta para o próximo gráfico da leitura. Uma escolha da pessoa
    /// não espera.
    fn time_to_wait(
        &self,
        request: &Request,
        previous: Option<&Drawing>,
        cx: &App,
    ) -> Option<Duration> {
        let is_live = matches!(request.content, Content::Live(_));
        let same_place = previous.is_some_and(|previous| {
            let old = &previous.request;
            old.folder == request.folder
                && old.kind == request.kind
                && old.coloring == request.coloring
                && old.area == request.area
        });
        if !is_live || !same_place {
            return None;
        }
        let since = cx.background_executor().now() - self.last_live?;
        LIVE_INTERVAL
            .checked_sub(since)
            .filter(|wait| !wait.is_zero())
    }

    fn show_drawing(&mut self, drawing: Option<Drawing>, cx: &mut Context<'_, Self>) {
        let drawing = drawing.map(Arc::new);
        self.picture
            .update(cx, |picture, cx| picture.show(drawing, cx));
        self.find_selection(cx);
        self.hovered = self.hovered.and_then(|_| self.hit(self.pointer, cx));
        cx.notify();
    }

    fn find_selection(&mut self, cx: &App) {
        let selected = self.session.read(cx).selected();
        self.selected = selected.and_then(|path| self.drawing(cx)?.find(path));
    }

    /// Forma embaixo de um ponto da janela.
    fn hit(&self, at: Point<Pixels>, cx: &App) -> Option<usize> {
        if self.picture.read(cx).is_moving() {
            return None;
        }
        let point = hectare_viz::Point {
            x: (at.x - self.bounds.left()).into(),
            y: (at.y - self.bounds.top()).into(),
        };
        self.drawing(cx)?.hit(point)
    }

    fn move_pointer(&mut self, at: Point<Pixels>, cx: &mut Context<'_, Self>) {
        let hovered = self.hit(at, cx);
        if hovered.is_some() || self.hovered.is_some() {
            cx.notify();
        }
        (self.hovered, self.pointer) = (hovered, at);
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<'_, Self>) {
        window.focus(&self.focus, cx);
        let Some(key) = self.key_at(event.position, cx) else {
            self.select(None, cx);
            return;
        };
        if event.click_count == 2 {
            self.enter(key, cx);
        } else {
            self.select(Some(key), cx);
        }
    }

    fn key_at(&self, at: Point<Pixels>, cx: &App) -> Option<Key> {
        let position = self.hit(at, cx)?;
        Some(self.drawing(cx)?.mark(position)?.key)
    }

    fn select(&self, key: Option<Key>, cx: &mut Context<'_, Self>) {
        let path = key.and_then(|key| self.drawing(cx)?.path(key));
        self.session.update(cx, |session, cx| {
            // A soma dos menores da própria pasta aberta não tem o que
            // selecionar na tabela.
            let path = path.filter(|path| path != session.folder());
            session.select(path, cx);
        });
    }

    fn enter(&self, key: Key, cx: &mut Context<'_, Self>) {
        let path = self.drawing(cx).and_then(|drawing| {
            drawing.folder_of(key)?;
            drawing.path(key)
        });
        if let Some(path) = path {
            self.session
                .update(cx, |session, cx| session.enter(path, cx));
        }
    }

    /// Guarda onde o gráfico está. Um tamanho novo pede outro cálculo.
    fn measure(this: &Entity<Self>, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        if this.read(cx).bounds == bounds {
            return;
        }
        // Durante o desenho, o pedido de desenhar de novo se perderia.
        let this = this.clone();
        window.defer(cx, move |_, cx| {
            this.update(cx, |this, cx| {
                this.bounds = bounds;
                this.refresh(cx);
            });
        });
    }

    /// Contornos do item sob o mouse e do selecionado.
    fn marks(&self, cx: &mut Context<'_, Self>) -> impl IntoElement + use<> {
        let this = cx.entity();
        canvas(
            {
                let this = this.clone();
                move |bounds, window, cx| Self::measure(&this, bounds, window, cx)
            },
            move |bounds, (), window, cx| {
                let charts = this.read(cx);
                let picture = charts.picture.read(cx);
                let (Some(drawing), false) = (picture.drawing().cloned(), picture.is_moving())
                else {
                    return;
                };
                let colors = cx.design().colors;
                let thick = cx.design().part(Part::Mark);
                let marks = [
                    (charts.hovered, colors.text, thick / 2.),
                    // Por dentro, uma linha da cor do fundo separa a marca de
                    // uma forma quase da mesma cor.
                    (charts.selected, colors.background, thick * 1.5),
                    (charts.selected, colors.focus, thick),
                ];
                for (position, color, width) in marks {
                    if let Some(position) = position {
                        paint::outline(&drawing, position, color, width, bounds, window, cx);
                    }
                }
            },
        )
        .absolute()
        .size_full()
    }

    /// O item selecionado, para quem usa um leitor de tela.
    fn spoken_selection(&self, cx: &App) -> Option<SharedString> {
        let tip = Tip::of(self.drawing(cx)?, self.selected?, cx)?;
        let mut text = tip.name.to_string();
        for line in &tip.lines {
            text.push_str(", ");
            text.push_str(line);
        }
        Some(text.into())
    }

    /// O que dizer quando não há formas.
    fn message(&self, cx: &App) -> Option<AnyElement> {
        let session = self.session.read(cx);
        let drawing = self.drawing(cx);
        let is_live = matches!(session.content(), Content::Live(_));
        let message = match drawing {
            Some(drawing) if drawing.len() > 1 => return None,
            _ if is_live => empty_state(
                IconName::HardDrive,
                t!("waiting.title"),
                t!("waiting.detail"),
                cx,
            ),
            // O cálculo leva menos que um piscar de olhos.
            None => return None,
            Some(drawing) if has_items(drawing) => empty_state(
                IconName::FolderOpen,
                t!("weightless.title"),
                t!("weightless.detail"),
                cx,
            ),
            Some(_) => empty_state(
                IconName::FolderOpen,
                t!("empty.title"),
                t!("empty.detail"),
                cx,
            ),
        };
        Some(message.absolute().into_any_element())
    }

    /// Pasta e item do menu aberto em um ponto da janela.
    fn target(&self, at: Point<Pixels>, cx: &App) -> Option<(ItemPath, bool)> {
        let drawing = self.drawing(cx)?;
        // Pelo teclado, o menu abre fora de qualquer forma.
        let key = self
            .key_at(at, cx)
            .or_else(|| Some(drawing.mark(self.selected?)?.key))?;
        let can_enter = drawing.folder_of(key).is_some();
        drawing.path(key).map(|path| (path, can_enter))
    }
}

fn has_items(drawing: &Drawing) -> bool {
    let root = drawing.mark(0).map(|mark| mark.key);
    matches!(root, Some(Key::Item(id)) if drawing.tree.children(id).next().is_some())
}

impl Focusable for Charts {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Charts {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let picture = AnyView::from(self.picture.clone());
        let whole = StyleRefinement::default().absolute().size_full();
        let is_focused = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let ring = is_focused && self.selected.is_none();
        let this = cx.weak_entity();
        let (session, item_menu) = (self.session.clone(), self.menu.clone());
        div()
            .id("chart")
            .test_support()
            .role(Role::GraphicsDocument)
            .aria_label(self.kind.label())
            .when_some(self.spoken_selection(cx), |this, text| {
                this.aria_description(text)
            })
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.step(false, cx)))
            .on_action(cx.listener(|this, _: &SelectInside, _, cx| this.go_inside(cx)))
            .on_action(cx.listener(|this, _: &SelectOutside, _, cx| this.go_outside(cx)))
            .on_action(cx.listener(|this, _: &EnterFolder, _, cx| this.enter_selected(cx)))
            .on_action(cx.listener(|this, _: &LeaveFolder, _, cx| {
                this.session.update(cx, |session, cx| session.go_up(cx));
            }))
            .on_action(cx.listener(|this, _: &Deselect, _, cx| this.select(None, cx)))
            .on_action(cx.listener(|this, _: &CopyPath, _, cx| {
                if let Some(path) = this.session.read(cx).selected().cloned() {
                    copy_path(&this.session, &path, cx);
                }
            }))
            .on_mouse_move(
                cx.listener(|this, event: &gpui_kit::MouseMoveEvent, _, cx| {
                    this.move_pointer(event.position, cx);
                }),
            )
            .on_hover(cx.listener(|this, is_inside: &bool, _, cx| {
                if !is_inside && this.hovered.take().is_some() {
                    cx.notify();
                }
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    window.focus(&this.focus, cx);
                    let key = this.key_at(event.position, cx);
                    this.hovered = None;
                    this.select(key, cx);
                }),
            )
            .child(picture.cached(whole))
            .child(self.marks(cx))
            .children(self.message(cx))
            .children(self.tooltip(window, cx))
            .when(ring, |this| {
                this.child(
                    div()
                        .absolute()
                        .size_full()
                        .border_1()
                        .border_color(cx.design().colors.focus),
                )
            })
            .context_menu(move |menu, window, cx| {
                let at = window.mouse_position();
                let target = this.read_with(cx, |this, cx| this.target(at, cx));
                match target {
                    Ok(Some((path, can_enter))) => item_menu(menu, &session, path, can_enter, cx),
                    _ => menu,
                }
            })
    }
}
