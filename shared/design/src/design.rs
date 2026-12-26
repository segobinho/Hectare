//! O tema em uso, ao alcance de todas as telas.

use crate::{
    color::Color,
    format::Language,
    library::{DEFAULT_THEME, Library},
    theme::{Mode, Palette, Theme},
};
use gpui_kit::{
    App, Global, Hsla, Pixels, Rgba, SharedString, Size,
    component::{Theme as KitTheme, ThemeMode},
    px, size,
};
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

/// Tamanho da letra escolhido pela pessoa.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Zoom {
    /// 90%.
    Small,
    /// 100%.
    #[default]
    Normal,
    /// 115%.
    Large,
}

impl Zoom {
    /// Os tamanhos, do menor para o maior.
    pub const ALL: [Self; 3] = [Self::Small, Self::Normal, Self::Large];

    /// Porcentagem em relação ao tamanho normal.
    #[must_use]
    pub const fn percent(self) -> u16 {
        match self {
            Self::Small => 90,
            Self::Normal => 100,
            Self::Large => 115,
        }
    }
}

/// O que a pessoa escolheu para a aparência.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// Identificador do tema.
    pub theme: String,
    /// Claro ou escuro.
    pub mode: Mode,
    /// Tamanho da letra.
    pub zoom: Zoom,
    /// Idioma dos textos, números e datas.
    pub language: Language,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            theme: DEFAULT_THEME.to_owned(),
            mode: Mode::Dark,
            zoom: Zoom::Normal,
            language: Language::from_system(),
        }
    }
}

/// Tamanho da janela ao abrir e o menor permitido.
#[must_use]
pub const fn window_size() -> (Size<Pixels>, Size<Pixels>) {
    (size(px(1200.), px(760.)), size(px(800.), px(500.)))
}

/// Distância entre elementos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    /// Entre linhas do mesmo texto.
    Hair,
    /// Entre um ícone e o seu texto.
    Small,
    /// Entre itens vizinhos.
    Medium,
    /// Entre grupos.
    Large,
    /// Das bordas de uma página.
    Page,
}

/// Tamanho de letra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextSize {
    /// Observação.
    Small,
    /// Tabelas e barras.
    Body,
    /// Páginas de texto, como as configurações.
    Page,
    /// Nome do programa.
    Brand,
    /// Título de página.
    Title,
}

/// Medida de uma parte fixa da tela.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Altura da barra do topo.
    Bar,
    /// Altura das abas.
    Tabs,
    /// Altura de uma linha de tabela.
    Row,
    /// Altura do rodapé.
    Footer,
    /// Altura de botões e campos.
    Control,
    /// Largura do menu lateral.
    Side,
    /// Lado de um ícone.
    Icon,
    /// Lado do símbolo do programa.
    Logo,
    /// Lado do símbolo na página "Sobre".
    Emblem,
    /// Lado do ícone de uma tela vazia.
    Picture,
    /// Espessura das barras de tamanho.
    Meter,
    /// Recuo de cada nível da árvore.
    Indent,
    /// Espessura do traço da aba ativa.
    Mark,
}

/// Canto arredondado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    /// Barras e peças pequenas.
    Small,
    /// Botões e campos.
    Control,
    /// Cartões e janelas.
    Large,
}

/// Cores prontas para desenhar. As funções são as de [`Palette`].
#[derive(Clone, Copy, Debug)]
#[expect(missing_docs, reason = "cada campo está descrito em `Palette`")]
pub struct Colors {
    pub bar: Hsla,
    pub bar_text: Hsla,
    pub bar_muted: Hsla,
    pub bar_border: Hsla,
    pub background: Hsla,
    pub panel: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub border: Hsla,
    pub divider: Hsla,
    pub accent: Hsla,
    pub accent_text: Hsla,
    pub selection: Hsla,
    pub selection_text: Hsla,
    pub fill: Hsla,
    pub focus: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
    pub danger_text: Hsla,
}

/// O tema em uso. As telas pedem cores e medidas por aqui, pelo nome da função.
#[derive(Clone, Debug)]
pub struct Design {
    /// Escolhas da pessoa.
    pub look: Look,
    /// Cores do tema.
    pub colors: Colors,
    /// Família da letra.
    pub font: SharedString,
    library: Library,
    palette: Palette,
    radius: f32,
    spacing: f32,
    zoom: f32,
}

impl Global for Design {}

/// Dá `cx.design()` às telas.
pub trait ActiveDesign {
    /// O tema em uso.
    fn design(&self) -> &Design;
}

impl ActiveDesign for App {
    fn design(&self) -> &Design {
        Design::global(self)
    }
}

impl Design {
    /// O tema em uso.
    #[must_use]
    pub fn global(cx: &App) -> &Self {
        cx.global()
    }

    /// Aplica escolhas e temas a todas as janelas abertas.
    ///
    /// Se o tema escolhido não existir, usa o padrão do programa.
    pub fn apply(look: Look, library: Library, cx: &mut App) {
        let Some(theme) = library
            .get(&look.theme)
            .or_else(|| library.get(DEFAULT_THEME))
            .cloned()
        else {
            // O tema padrão faz parte do programa, e um teste confere se é válido.
            return;
        };
        rust_i18n::set_locale(look.language.code());
        let design = Self::new(look, library, &theme);
        design.apply_to_kit(cx);
        cx.set_global(design);
        cx.refresh_windows();
    }

    /// Troca só as escolhas da pessoa.
    pub fn change(cx: &mut App, change: impl FnOnce(&mut Look)) {
        let Self {
            mut look, library, ..
        } = Self::global(cx).clone();
        change(&mut look);
        Self::apply(look, library, cx);
    }

    /// Troca a lista de temas.
    ///
    /// Se o tema em uso passou a ter erro, a última versão boa dele continua.
    pub fn reload(mut library: Library, cx: &mut App) {
        let Self {
            look, library: old, ..
        } = Self::global(cx).clone();
        library.keep_failed(&look.theme, &old);
        Self::apply(look, library, cx);
    }

    /// Temas disponíveis e arquivos com erro.
    #[must_use]
    pub const fn library(&self) -> &Library {
        &self.library
    }

    /// Nome de um tema no idioma em uso.
    #[must_use]
    pub fn theme_name(&self, theme: &Theme) -> SharedString {
        match (&theme.name_en, self.look.language) {
            (Some(name), Language::English) => name.clone().into(),
            _ => theme.name.clone().into(),
        }
    }

    fn new(look: Look, library: Library, theme: &Theme) -> Self {
        let palette = *theme.palette(look.mode);
        Self {
            colors: Colors::from(&palette),
            font: theme.font.clone().into(),
            library,
            palette,
            radius: theme.radius,
            spacing: theme.spacing,
            zoom: f32::from(look.zoom.percent()) / 100.,
            look,
        }
    }

    /// Distância entre elementos.
    #[must_use]
    pub fn space(&self, space: Space) -> Pixels {
        let base = match space {
            Space::Hair => 2.,
            Space::Small => 8.,
            Space::Medium => 14.,
            Space::Large => 16.,
            Space::Page => 26.,
        };
        px(base * self.spacing * self.zoom)
    }

    /// Tamanho de letra.
    #[must_use]
    pub fn text(&self, size: TextSize) -> Pixels {
        let base = match size {
            TextSize::Small => 12.,
            TextSize::Body => 13.,
            TextSize::Page => 14.,
            TextSize::Brand => 15.,
            TextSize::Title => 22.,
        };
        px(base * self.zoom)
    }

    /// Medida de uma parte fixa da tela, em pixels inteiros para que as linhas
    /// finas não borrem.
    #[must_use]
    pub fn part(&self, part: Part) -> Pixels {
        let base = match part {
            Part::Bar => 44.,
            Part::Tabs => 38.,
            // Só a linha da tabela acompanha o espaçamento do tema.
            Part::Row => 30. * self.spacing,
            Part::Footer => 48.,
            Part::Control => 30.,
            Part::Side => 190.,
            Part::Icon => 16.,
            Part::Logo => 26.,
            Part::Emblem => 96.,
            Part::Picture => 40.,
            Part::Meter => 6.,
            Part::Indent => 18.,
            Part::Mark => 3.,
        };
        px((base * self.zoom).round())
    }

    /// Largura que cabe `count` algarismos no texto comum.
    #[must_use]
    pub fn digits(&self, count: u16) -> Pixels {
        // Largura do algarismo mais largo entre as letras dos temas.
        const DIGIT: f32 = 0.64;
        self.text(TextSize::Body) * (f32::from(count) * DIGIT)
    }

    /// Canto arredondado. Um tema de cantos retos não arredonda nada.
    #[must_use]
    pub fn corner(&self, corner: Corner) -> Pixels {
        let base = self.radius;
        px(match corner {
            _ if base == 0. => 0.,
            Corner::Small => base,
            Corner::Control => base * 2. + 1.,
            Corner::Large => base + 4.,
        })
    }

    /// Passa as escolhas para os componentes prontos do `gpui-kit`.
    fn apply_to_kit(&self, cx: &mut App) {
        let mode = match self.look.mode {
            Mode::Light => ThemeMode::Light,
            Mode::Dark => ThemeMode::Dark,
        };
        KitTheme::change(mode, None, cx);
        let palette = &self.palette;
        let on = |back: Color, front: Color, amount| hsla(back.mix(front, amount));
        KitTheme::update(cx, |theme| {
            theme.font_family = self.font.clone();
            // Os textos dos componentes prontos têm 0,875 deste valor.
            theme.font_size = self.text(TextSize::Body) / 0.875;
            theme.radius = self.corner(Corner::Control);
            theme.radius_lg = self.corner(Corner::Large);
            theme.shadow = false;

            let colors = self.colors;
            theme.background = colors.background;
            theme.foreground = colors.text;
            theme.muted = colors.panel;
            theme.muted_foreground = colors.muted;
            theme.border = colors.divider;
            theme.input = colors.border;
            theme.ring = colors.focus;
            theme.caret = colors.text;
            theme.title_bar = colors.bar;
            theme.title_bar_border = colors.divider;

            // O texto do item sob o mouse continua o mesmo, só o fundo muda.
            let hover = colors.text.opacity(0.1);
            let pressed = colors.text.opacity(0.2);
            theme.accent = hover;
            theme.accent_foreground = colors.text;
            theme.button = colors.text.opacity(0.);
            theme.button_foreground = colors.text;
            theme.button_hover = hover;
            theme.button_active = pressed;
            theme.secondary = colors.panel;
            theme.secondary_foreground = colors.text;
            theme.secondary_hover = hover;
            theme.secondary_active = pressed;

            let primary_hover = on(palette.accent, palette.accent_text, 0.12);
            let primary_active = on(palette.accent, palette.accent_text, 0.24);
            theme.primary = colors.accent;
            theme.primary_foreground = colors.accent_text;
            theme.primary_hover = primary_hover;
            theme.primary_active = primary_active;
            theme.button_primary = colors.accent;
            theme.button_primary_foreground = colors.accent_text;
            theme.button_primary_hover = primary_hover;
            theme.button_primary_active = primary_active;
            theme.danger = colors.danger;
            theme.danger_foreground = colors.danger_text;
            theme.danger_hover = on(palette.danger, palette.danger_text, 0.12);
            theme.danger_active = on(palette.danger, palette.danger_text, 0.24);

            theme.popover = colors.background;
            theme.popover_foreground = colors.text;
            theme.selection = colors.accent.opacity(0.4);
            theme.switch = colors.border;
            theme.switch_thumb = colors.background;
            theme.scrollbar = colors.text.opacity(0.);
            theme.scrollbar_thumb = colors.muted.opacity(0.5);
            theme.scrollbar_thumb_hover = colors.muted;

            theme.table = colors.panel;
            theme.table_head = colors.panel;
            theme.table_head_foreground = colors.muted;
            theme.table_hover = colors.text.opacity(0.08);
            theme.table_active = colors.selection;
            theme.table_active_border = colors.selection;
            // As linhas não têm divisória: a barra de tamanho já guia os olhos.
            theme.table_row_border = colors.text.opacity(0.);
        });
    }
}

impl From<&Palette> for Colors {
    fn from(palette: &Palette) -> Self {
        Self {
            bar: hsla(palette.bar),
            bar_text: hsla(palette.bar_text),
            bar_muted: hsla(palette.bar_muted),
            bar_border: hsla(palette.bar_border),
            background: hsla(palette.background),
            panel: hsla(palette.panel),
            text: hsla(palette.text),
            muted: hsla(palette.muted),
            border: hsla(palette.border),
            divider: hsla(palette.divider),
            accent: hsla(palette.accent),
            accent_text: hsla(palette.accent_text),
            selection: hsla(palette.selection),
            selection_text: hsla(palette.selection_text),
            fill: hsla(palette.fill),
            focus: hsla(palette.focus),
            success: hsla(palette.success),
            warning: hsla(palette.warning),
            danger: hsla(palette.danger),
            danger_text: hsla(palette.danger_text),
        }
    }
}

fn hsla(color: Color) -> Hsla {
    let [r, g, b] = color.channels();
    Rgba { r, g, b, a: 1. }.into()
}
