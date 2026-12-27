//! Arquivo de tema e as cores calculadas a partir dele.

use crate::color::Color;
use serde::{Deserialize, Serialize};
use std::{fmt, ops::RangeInclusive};

#[cfg(test)]
mod tests;

/// Quantos tipos de arquivo têm cor própria.
pub const KINDS: usize = 8;

/// Faixas aceitas. Fora delas, a tela deixaria de funcionar.
const RADIUS: RangeInclusive<f32> = 0. ..=12.;
const SPACING: RangeInclusive<f32> = 0.8..=1.5;

/// Claro ou escuro.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Fundo claro.
    Light,
    /// Fundo escuro.
    #[default]
    Dark,
}

/// Um tema, com as cores dos dois modos já completas.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// Nome mostrado na tela.
    pub name: String,
    /// Nome em inglês, se for outro.
    pub name_en: Option<String>,
    /// Família da letra. Precisa estar no programa ou instalada no sistema.
    pub font: String,
    /// Canto das formas pequenas, em pixels.
    pub radius: f32,
    /// Multiplica as alturas e as distâncias.
    pub spacing: f32,
    light: Palette,
    dark: Palette,
}

/// Cores de um modo, pelo nome da função que cumprem.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// Barra do topo da janela.
    pub bar: Color,
    /// Texto da barra do topo.
    pub bar_text: Color,
    /// Texto secundário da barra do topo.
    pub bar_muted: Color,
    /// Borda dos botões da barra do topo.
    pub bar_border: Color,
    /// Sinal de que está tudo bem, na barra do topo.
    pub bar_success: Color,
    /// Sinal de atenção, na barra do topo.
    pub bar_warning: Color,
    /// Fundo da janela.
    pub background: Color,
    /// Fundo da tabela, dos cartões e do rodapé.
    pub panel: Color,
    /// Texto principal.
    pub text: Color,
    /// Texto secundário.
    pub muted: Color,
    /// Borda de botões e campos.
    pub border: Color,
    /// Linha que separa partes da tela e fundo das barras de tamanho.
    pub divider: Color,
    /// Ação principal e aba ativa.
    pub accent: Color,
    /// Texto sobre o destaque.
    pub accent_text: Color,
    /// Linha selecionada.
    pub selection: Color,
    /// Texto da linha selecionada.
    pub selection_text: Color,
    /// Parte cheia das barras de tamanho.
    pub fill: Color,
    /// Contorno do item com o foco do teclado.
    pub focus: Color,
    /// Deu certo.
    pub success: Color,
    /// Pede atenção.
    pub warning: Color,
    /// Erro ou ação que não volta.
    pub danger: Color,
    /// Texto sobre a cor de perigo.
    pub danger_text: Color,
    /// Fundo das pastas no gráfico.
    pub chart_folder: Color,
    /// Um por tipo de arquivo.
    pub kinds: [Color; KINDS],
    /// No gráfico do que mudou: novo ou maior, menor e igual.
    pub changes: [Color; 3],
}

/// O arquivo como a pessoa escreve. Um campo desconhecido é erro, para que um
/// nome digitado errado não passe despercebido.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: String,
    name_en: Option<String>,
    font: String,
    radius: f32,
    spacing: f32,
    light: Option<Colors>,
    dark: Option<Colors>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Colors {
    bar: Color,
    background: Color,
    text: Color,
    accent: Color,
    bar_text: Option<Color>,
    bar_muted: Option<Color>,
    bar_border: Option<Color>,
    panel: Option<Color>,
    muted: Option<Color>,
    border: Option<Color>,
    divider: Option<Color>,
    accent_text: Option<Color>,
    selection: Option<Color>,
    selection_text: Option<Color>,
    fill: Option<Color>,
    focus: Option<Color>,
    success: Option<Color>,
    warning: Option<Color>,
    danger: Option<Color>,
    danger_text: Option<Color>,
    chart_folder: Option<Color>,
    kinds: Option<[Color; KINDS]>,
    changes: Option<[Color; 3]>,
}

/// O que há de errado em um arquivo de tema.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeError {
    /// Linha do problema, quando ela é conhecida.
    pub line: Option<usize>,
    /// O problema.
    pub problem: ThemeProblem,
}

/// Problemas que a tela sabe explicar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThemeProblem {
    /// Um texto sem as aspas do fim.
    OpenQuote,
    /// Vírgula faltando ou sobrando.
    Comma,
    /// O texto não segue o formato JSON.
    Syntax,
    /// Campo que não existe.
    UnknownField(String),
    /// Campo obrigatório ausente.
    MissingField(String),
    /// Cor fora do formato `#RRGGBB`.
    InvalidColor(String),
    /// Valor de outro tipo, como um texto no lugar de um número.
    WrongValue,
    /// Número fora da faixa aceita.
    OutOfRange(&'static str),
    /// O arquivo não pôde ser aberto.
    Unreadable,
}

impl Theme {
    /// Lê o conteúdo de um arquivo de tema.
    ///
    /// # Errors
    ///
    /// Devolve a linha e o problema se o arquivo não puder ser usado.
    pub fn parse(text: &str) -> Result<Self, ThemeError> {
        let file: File = serde_json::from_str(text).map_err(|error| ThemeError::from(&error))?;
        for (name, value, range) in [
            ("radius", file.radius, RADIUS),
            ("spacing", file.spacing, SPACING),
        ] {
            if !range.contains(&value) {
                return Err(ThemeProblem::OutOfRange(name).into());
            }
        }
        // Quem escreve um tema só escuro, por exemplo, usa as mesmas cores nos
        // dois modos.
        let (light, dark) = match (file.light, file.dark) {
            (Some(light), Some(dark)) => (light, dark),
            (Some(only), None) | (None, Some(only)) => (only, only),
            (None, None) => return Err(ThemeProblem::MissingField("light".into()).into()),
        };
        Ok(Self {
            name: file.name,
            name_en: file.name_en,
            font: file.font,
            radius: file.radius,
            spacing: file.spacing,
            light: light.complete(),
            dark: dark.complete(),
        })
    }

    /// Cores de um modo.
    #[must_use]
    pub const fn palette(&self, mode: Mode) -> &Palette {
        match mode {
            Mode::Light => &self.light,
            Mode::Dark => &self.dark,
        }
    }
}

impl Colors {
    /// Calcula o que o arquivo não trouxe.
    fn complete(self) -> Palette {
        let Self {
            bar,
            background,
            text,
            accent,
            ..
        } = self;
        let toward_text = |amount| background.mix(text, amount);
        let bar_text = self.bar_text.unwrap_or(bar.ink());
        let selection = self.selection.unwrap_or(accent);
        // As cores dos estados dependem de o fundo ser claro ou escuro, e não
        // do nome do modo, porque um tema pode ter um modo só.
        let states = Common::on(background);
        let (success, warning) = (
            self.success.unwrap_or(states.success),
            self.warning.unwrap_or(states.warning),
        );
        // A barra pode ser escura em um modo claro.
        let on_bar = |own: Color, other| if own.contrast(bar) >= 3. { own } else { other };
        let danger = self.danger.unwrap_or(states.danger);
        // O foco precisa aparecer mesmo quando o destaque é parecido com o fundo.
        let focus = if accent.contrast(background) >= 3. {
            accent
        } else {
            text
        };
        Palette {
            bar,
            bar_text,
            bar_muted: self.bar_muted.unwrap_or(bar_text.mix(bar, 0.28)),
            bar_border: self.bar_border.unwrap_or(bar.mix(bar_text, 0.45)),
            bar_success: on_bar(success, Common::on(bar).success),
            bar_warning: on_bar(warning, Common::on(bar).warning),
            background,
            panel: self.panel.unwrap_or(toward_text(0.04)),
            text,
            muted: self.muted.unwrap_or(text.mix(background, 0.32)),
            border: self.border.unwrap_or(toward_text(0.54)),
            divider: self.divider.unwrap_or(toward_text(0.15)),
            accent,
            accent_text: self.accent_text.unwrap_or(accent.ink()),
            selection,
            selection_text: self.selection_text.unwrap_or(selection.ink()),
            fill: self.fill.unwrap_or(text.mix(accent, 0.2)),
            focus: self.focus.unwrap_or(focus),
            success,
            warning,
            danger,
            danger_text: self.danger_text.unwrap_or(danger.ink()),
            chart_folder: self.chart_folder.unwrap_or(toward_text(0.05)),
            kinds: self.kinds.unwrap_or(states.kinds),
            changes: self.changes.unwrap_or(states.changes),
        }
    }
}

/// Cores iguais em todos os temas, a não ser que o arquivo diga outra coisa.
struct Common {
    success: Color,
    warning: Color,
    danger: Color,
    kinds: [Color; KINDS],
    changes: [Color; 3],
}

impl Common {
    /// As que se leem sobre este fundo.
    fn on(back: Color) -> &'static Self {
        if back.ink() == Color::WHITE {
            &ON_DARK
        } else {
            &ON_LIGHT
        }
    }
}

static ON_LIGHT: Common = Common {
    success: Color::new(0x1B, 0x6B, 0x3A),
    warning: Color::new(0x8A, 0x4B, 0x00),
    danger: Color::new(0xA5, 0x28, 0x1B),
    kinds: [
        Color::new(0x01, 0x43, 0x5C),
        Color::new(0x04, 0x97, 0xB8),
        Color::new(0x8A, 0x39, 0x89),
        Color::new(0x9C, 0x87, 0x1C),
        Color::new(0xC9, 0x65, 0x87),
        Color::new(0x69, 0x23, 0x01),
        Color::new(0x0E, 0x6A, 0x07),
        Color::new(0x67, 0x64, 0x5F),
    ],
    changes: [
        Color::new(0xD9, 0x69, 0x1E),
        Color::new(0x17, 0x60, 0x3A),
        Color::new(0x7D, 0x8E, 0x91),
    ],
};

static ON_DARK: Common = Common {
    success: Color::new(0x8F, 0xD6, 0x94),
    warning: Color::new(0xFF, 0xB0, 0x7A),
    danger: Color::new(0xFF, 0x9C, 0x8F),
    kinds: [
        Color::new(0x0B, 0x80, 0xA5),
        Color::new(0x6C, 0xE8, 0xF5),
        Color::new(0xD6, 0x97, 0xE7),
        Color::new(0xDB, 0xF5, 0x94),
        Color::new(0xFE, 0xBE, 0xA9),
        Color::new(0xBD, 0x5A, 0x52),
        Color::new(0xA1, 0xC5, 0x65),
        Color::new(0x9B, 0x98, 0x93),
    ],
    // O verde de "deu certo" se confundiria com o laranja no daltonismo.
    changes: [
        Color::new(0xFF, 0xB0, 0x7A),
        Color::new(0x2E, 0x8B, 0x57),
        Color::new(0x6F, 0x82, 0x86),
    ],
};

impl From<ThemeProblem> for ThemeError {
    fn from(problem: ThemeProblem) -> Self {
        Self {
            line: None,
            problem,
        }
    }
}

impl From<&serde_json::Error> for ThemeError {
    /// O `serde_json` só descreve o problema em um texto em inglês. As frases
    /// usadas aqui têm testes, então uma mudança nelas não passa despercebida.
    fn from(error: &serde_json::Error) -> Self {
        let text = error.to_string();
        let quoted = || text.split('`').nth(1).unwrap_or_default().to_owned();
        let has = |part: &str| text.contains(part);
        let problem = if has("while parsing a string") {
            ThemeProblem::OpenQuote
        } else if has("expected `,`") || has("trailing comma") {
            ThemeProblem::Comma
        } else if has("unknown field") {
            ThemeProblem::UnknownField(quoted())
        } else if has("missing field") {
            ThemeProblem::MissingField(quoted())
        } else if has("invalid color") {
            ThemeProblem::InvalidColor(quoted())
        } else if error.is_data() {
            ThemeProblem::WrongValue
        } else {
            ThemeProblem::Syntax
        };
        // Sem as aspas do fim, a leitura só para no começo da linha seguinte.
        let after_break = has("control character") && error.column() == 0;
        let line = error.line() - usize::from(after_break && error.line() > 1);
        Self {
            line: (line > 0).then_some(line),
            problem,
        }
    }
}

impl fmt::Display for ThemeProblem {
    /// Texto para registros e testes. A tela usa a versão traduzida.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
