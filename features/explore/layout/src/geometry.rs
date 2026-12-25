//! Formas dos gráficos. As medidas são em pixels lógicos.

/// Um ponto. O eixo vertical cresce para baixo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    /// Distância horizontal.
    pub x: f32,
    /// Distância vertical.
    pub y: f32,
}

/// Um retângulo, guardado pelas bordas.
///
/// Vizinhos têm exatamente a mesma borda, sem fresta nem sobreposição. Com
/// posição e tamanho, a soma dos dois seria arredondada.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Borda esquerda.
    pub left: f32,
    /// Borda de cima.
    pub top: f32,
    /// Borda direita.
    pub right: f32,
    /// Borda de baixo.
    pub bottom: f32,
}

impl Rect {
    /// Retângulo do canto de cima, à esquerda, até `width` por `height`.
    #[must_use]
    pub const fn from_size(width: f32, height: f32) -> Self {
        Self {
            left: 0.0,
            top: 0.0,
            right: width,
            bottom: height,
        }
    }

    /// Largura.
    #[must_use]
    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    /// Altura.
    #[must_use]
    pub fn height(&self) -> f32 {
        self.bottom - self.top
    }

    /// Indica se o ponto está dentro. As bordas direita e de baixo pertencem
    /// ao vizinho.
    #[must_use]
    pub fn contains(&self, point: Point) -> bool {
        point.x >= self.left && point.x < self.right && point.y >= self.top && point.y < self.bottom
    }
}

/// Uma fatia de anel, com o centro do gráfico na origem.
///
/// Os ângulos são em radianos. Começam no alto e crescem no sentido horário.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arc {
    /// Ângulo inicial.
    pub start: f32,
    /// Ângulo final.
    pub end: f32,
    /// Distância do centro à borda de dentro.
    pub inner: f32,
    /// Distância do centro à borda de fora.
    pub outer: f32,
}
