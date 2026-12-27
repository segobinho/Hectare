//! O gráfico calculado, sem nada de tela. É montado fora da thread da tela.

use super::{ChartKind, Coloring};
use hectare_core::{ByteSize, EntryKind, ItemPath, NodeId, Timestamp, Tree};
use hectare_session::Content;
use hectare_viz::{
    Arc as Slice, Cell, Chart, ColorBy, Key, Point, Rect, SunburstOptions, Tile, Tone,
    TreemapOptions, change_tones, sunburst, tones, treemap,
};
use std::{collections::HashMap, f32::consts::PI, fmt, sync::Arc};

#[cfg(test)]
mod tests;

/// Bytes que cada item da árvore ganhou ou perdeu desde outra data. `None` se não
/// dá para saber.
#[derive(Clone)]
pub struct Differences(Arc<dyn Fn(NodeId) -> Option<i64> + Send + Sync>);

impl Differences {
    /// `find` é chamada fora da thread da tela, uma vez por forma, e também ao
    /// escrever os números.
    pub fn new(find: impl Fn(NodeId) -> Option<i64> + Send + Sync + 'static) -> Self {
        Self(Arc::new(find))
    }

    /// Diferença de um item.
    #[must_use]
    pub fn of(&self, item: NodeId) -> Option<i64> {
        (self.0)(item)
    }
}

impl PartialEq for Differences {
    /// Indica se vêm da mesma comparação.
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl fmt::Debug for Differences {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Differences")
    }
}

/// Formas durante a leitura. O gráfico muda várias vezes por segundo, e os
/// itens pequenos só piscariam.
const LIVE_LIMIT: usize = 2_000;

/// Medidas do lugar em que o gráfico vai aparecer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Area {
    pub width: f32,
    pub height: f32,
    /// Altura da faixa com o nome de uma pasta.
    pub label: f32,
}

impl Area {
    /// Onde fica o centro do sunburst.
    pub fn center(&self) -> Point {
        Point {
            x: self.width / 2.,
            y: self.height / 2.,
        }
    }

    fn radius(&self) -> f32 {
        self.width.min(self.height) / 2.
    }
}

/// O que define o gráfico inteiro.
#[derive(Clone, Debug)]
pub(crate) struct Request {
    pub content: Content,
    pub folder: ItemPath,
    pub kind: ChartKind,
    pub coloring: Coloring,
    /// Com elas, a cor e os números mostram o que mudou, e não [`Coloring`].
    pub differences: Option<Differences>,
    pub area: Area,
}

impl Request {
    /// Indica se as posições seriam as mesmas. A cor pode ser outra.
    fn has_same_shapes(&self, other: &Self) -> bool {
        self.content.is_same(&other.content)
            && self.folder == other.folder
            && self.kind == other.kind
            && self.area == other.area
    }

    /// Indica se só a árvore pronta foi trocada por uma mais nova.
    fn is_update_of(&self, other: &Self) -> bool {
        matches!(
            (&self.content, &other.content),
            (Content::Ready(_), Content::Ready(_))
        ) && self.folder == other.folder
            && self.kind == other.kind
            && self.area == other.area
    }

    pub fn is_same(&self, other: &Self) -> bool {
        self.coloring == other.coloring
            && self.differences == other.differences
            && self.has_same_shapes(other)
    }
}

/// As formas, conforme o gráfico.
#[derive(Debug)]
pub(crate) enum Shapes {
    Treemap(Chart<Tile>),
    Sunburst(Chart<Slice>),
}

/// Um gráfico pronto para pintar.
#[derive(Debug)]
pub(crate) struct Drawing {
    pub request: Request,
    /// A árvore pronta, ou o resumo da leitura em andamento.
    pub tree: Arc<Tree>,
    pub shapes: Arc<Shapes>,
    /// Significado da cor de cada forma, na mesma ordem.
    pub tones: Vec<Tone>,
    /// Posição de cada forma.
    index: Arc<HashMap<Key, usize>>,
}

/// O que se sabe de uma forma, sem depender do gráfico.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Mark {
    pub key: Key,
    pub size: ByteSize,
    /// Quantos itens ela junta.
    pub count: u32,
}

impl Drawing {
    /// Calcula o gráfico. `previous` empresta as formas se só a cor mudou.
    ///
    /// Devolve `None` se ainda não há nada da pasta pedida.
    pub fn build(request: Request, previous: Option<&Self>) -> Option<Self> {
        let reused = previous.filter(|previous| previous.request.has_same_shapes(&request));
        let (tree, shapes, index) = if let Some(previous) = reused {
            let Self {
                tree,
                shapes,
                index,
                ..
            } = previous;
            (tree.clone(), shapes.clone(), index.clone())
        } else {
            let (tree, folder) = source(&request)?;
            let shapes = previous
                .filter(|previous| request.is_update_of(&previous.request))
                .and_then(|previous| previous.updated_shapes(&tree, folder));
            let shapes = shapes.or_else(|| shapes_of(&tree, folder, &request))?;
            let index = match &shapes {
                Shapes::Treemap(chart) => index(chart),
                Shapes::Sunburst(chart) => index(chart),
            };
            (tree, Arc::new(shapes), Arc::new(index))
        };
        let mut drawing = Self {
            request,
            tree,
            shapes,
            tones: Vec::new(),
            index,
        };
        drawing.tones = drawing.find_tones();
        Some(drawing)
    }

    /// As mesmas formas para uma árvore mais nova, se a diferença não fosse
    /// visível.
    fn updated_shapes(&self, tree: &Tree, folder: NodeId) -> Option<Shapes> {
        let area = self.request.area;
        Some(match &*self.shapes {
            Shapes::Treemap(chart) => {
                let area = area.width * area.height;
                Shapes::Treemap(chart.updated(&self.tree, tree, folder, area)?)
            }
            Shapes::Sunburst(chart) => {
                let area = PI * area.radius().powi(2);
                Shapes::Sunburst(chart.updated(&self.tree, tree, folder, area)?)
            }
        })
    }

    fn is_live(&self) -> bool {
        matches!(self.request.content, Content::Live(_))
    }

    fn find_tones(&self) -> Vec<Tone> {
        if let Some(differences) = &self.request.differences {
            let find = |id| differences.of(id);
            return match &*self.shapes {
                Shapes::Treemap(chart) => change_tones(chart, find),
                Shapes::Sunburst(chart) => change_tones(chart, find),
            };
        }
        let by = match self.request.coloring {
            Coloring::Kind => ColorBy::Kind,
            Coloring::Age => ColorBy::Age {
                now: Timestamp::now(),
            },
            Coloring::Depth => ColorBy::Depth,
        };
        match &*self.shapes {
            Shapes::Treemap(chart) => self.tones_of(chart, by),
            Shapes::Sunburst(chart) => self.tones_of(chart, by),
        }
    }

    fn tones_of<S>(&self, chart: &Chart<S>, by: ColorBy) -> Vec<Tone> {
        let mut tones = tones(&self.tree, chart, by);
        // Durante a leitura, o resumo não traz tudo que há em uma pasta
        // fechada. O tipo que mais ocupa espaço nela seria um palpite.
        if self.is_live() && by == ColorBy::Kind {
            for (tone, cell) in tones.iter_mut().zip(chart.cells()) {
                if !cell.is_open() && self.folder_of(cell.key).is_some() {
                    *tone = Tone::Smaller;
                }
            }
        }
        tones
    }

    /// Quantas formas há, contando a pasta aberta.
    pub fn len(&self) -> usize {
        match &*self.shapes {
            Shapes::Treemap(chart) => chart.cells().len(),
            Shapes::Sunburst(chart) => chart.cells().len(),
        }
    }

    /// O que mudou em um item, se o gráfico mostra isso e dá para saber.
    pub fn difference(&self, key: Key) -> Option<i64> {
        let Key::Item(id) = key else { return None };
        self.request.differences.as_ref()?.of(id)
    }

    pub fn position(&self, key: Key) -> Option<usize> {
        self.index.get(&key).copied()
    }

    pub fn mark(&self, position: usize) -> Option<Mark> {
        fn mark<S>(cell: &Cell<S>) -> Mark {
            Mark {
                key: cell.key,
                size: cell.size,
                count: cell.count,
            }
        }
        match &*self.shapes {
            Shapes::Treemap(chart) => chart.cells().get(position).map(mark),
            Shapes::Sunburst(chart) => chart.cells().get(position).map(mark),
        }
    }

    /// Forma em um ponto da área. A pasta aberta não conta: ela está em volta
    /// de tudo.
    pub fn hit(&self, point: Point) -> Option<usize> {
        let key = match &*self.shapes {
            Shapes::Treemap(chart) => chart.hit(point)?.key,
            Shapes::Sunburst(chart) => {
                let center = self.request.area.center();
                let from_center = Point {
                    x: point.x - center.x,
                    y: point.y - center.y,
                };
                chart.hit(from_center)?.key
            }
        };
        self.position(key).filter(|&position| position > 0)
    }

    /// Endereço do item de uma forma. O da soma dos menores é o da pasta deles.
    pub fn path(&self, key: Key) -> Option<ItemPath> {
        let (Key::Item(id) | Key::Smaller(id)) = key;
        let inside = self.tree.item_path(id)?;
        if !self.is_live() {
            return Some(inside);
        }
        // O resumo começa na pasta aberta.
        let base = self.request.folder.clone();
        Some(inside.names().fold(base, |path, name| path.child(name)))
    }

    /// Pasta em que dá para entrar a partir de uma forma.
    pub fn folder_of(&self, key: Key) -> Option<NodeId> {
        let (Key::Item(id) | Key::Smaller(id)) = key;
        let entry = self.tree.get(id)?;
        (entry.kind() == EntryKind::Dir && !entry.is_ignored()).then_some(id)
    }

    /// Forma que representa um item: a dele, a soma em que ele entrou ou a
    /// pasta fechada em que ele está.
    pub fn find(&self, path: &ItemPath) -> Option<usize> {
        let folder = &self.request.folder;
        if path == folder || !path.is_within(folder) {
            return None;
        }
        let skip = folder.names().count();
        let mut last = match self.mark(0)?.key {
            Key::Item(id) | Key::Smaller(id) => id,
        };
        let mut shown = None;
        for name in path.names().skip(skip) {
            let mut children = self.tree.children(last);
            let child = children.find(|entry| entry.name() == name);
            let own = child.and_then(|entry| self.position(Key::Item(entry.id())));
            // Quem não aparece sozinho está na soma dos menores, se ela existe.
            let sum = || self.position(Key::Smaller(last));
            shown = own.or_else(sum).or(shown);
            match child {
                Some(entry) if own.is_some() => last = entry.id(),
                _ => break,
            }
        }
        shown
    }

    /// Itens que aparecem dentro de uma forma, do maior para o menor.
    pub fn inside(&self, position: usize) -> Vec<Key> {
        fn keys<S>(chart: &Chart<S>, position: usize) -> Vec<Key> {
            let cell = chart.cells().get(position);
            let children = cell.map(|cell| chart.children(cell)).unwrap_or_default();
            children.iter().map(|cell| cell.key).collect()
        }
        match &*self.shapes {
            Shapes::Treemap(chart) => keys(chart, position),
            Shapes::Sunburst(chart) => keys(chart, position),
        }
    }

    /// Forma da pasta que contém outra.
    pub fn around(&self, position: usize) -> Option<usize> {
        let parent = match self.mark(position)?.key {
            Key::Item(id) => self.tree.get(id)?.parent()?,
            Key::Smaller(id) => id,
        };
        self.position(Key::Item(parent))
    }
}

/// Árvore de onde sai o gráfico, e a pasta dentro dela.
fn source(request: &Request) -> Option<(Arc<Tree>, NodeId)> {
    match &request.content {
        Content::Empty => None,
        Content::Ready(tree) => Some((tree.clone(), tree.find(&request.folder)?)),
        Content::Live(preview) => {
            let outline = preview.outline.as_ref();
            let outline = outline.filter(|outline| outline.folder == request.folder)?;
            Some((outline.tree.clone(), outline.tree.root().id()))
        }
    }
}

fn shapes_of(tree: &Tree, folder: NodeId, request: &Request) -> Option<Shapes> {
    let area = request.area;
    let limit = match request.content {
        Content::Live(_) => LIVE_LIMIT,
        Content::Empty | Content::Ready(_) => usize::MAX,
    };
    Some(match request.kind {
        ChartKind::Treemap => {
            let mut options = TreemapOptions {
                header: area.label,
                ..TreemapOptions::default()
            };
            options.limit = options.limit.min(limit);
            let rect = Rect::from_size(area.width, area.height);
            Shapes::Treemap(treemap(tree, folder, rect, &options)?)
        }
        ChartKind::Sunburst => {
            let radius = area.radius();
            let mut options = SunburstOptions {
                // O centro mostra o total, que precisa caber.
                hole: (radius * 0.34).clamp(area.label * 2.5, area.label * 5.),
                ..SunburstOptions::default()
            };
            options.limit = options.limit.min(limit);
            Shapes::Sunburst(sunburst(tree, folder, radius, &options)?)
        }
    })
}

fn index<S>(chart: &Chart<S>) -> HashMap<Key, usize> {
    let cells = chart.cells().iter().enumerate();
    cells.map(|(position, cell)| (cell.key, position)).collect()
}
