//! Opções da linha de comando.

use clap::{Parser, Subcommand, ValueEnum};
use hectare_analyze::{AgeFilter, Filter};
use hectare_core::{Age, ByteSize, FileKind, ItemPath, Unit};
use hectare_scan::Engine;
use std::{num::NonZeroUsize, path::PathBuf};

#[cfg(test)]
mod tests;

/// Mostra o que ocupa espaço no disco.
#[derive(Debug, Parser)]
#[command(name = "hectare", version)]
pub(crate) struct Args {
    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Varre uma pasta e mostra os maiores itens dela.
    Scan(ScanArgs),
    /// Varre uma pasta e procura arquivos dentro dela.
    Search(SearchArgs),
    /// Varre uma pasta e salva o resultado, para comparar depois.
    Save(SaveArgs),
    /// Mostra o que mudou entre duas leituras salvas, ou entre uma e agora.
    Diff(DiffArgs),
    /// Lista os discos que podem ser varridos.
    Volumes(VolumesArgs),
}

#[derive(Debug, clap::Args)]
pub(crate) struct VolumesArgs {
    /// Mostra o resultado em JSON.
    #[arg(long)]
    pub(crate) json: bool,
}

/// O que ler, e como.
#[derive(Debug, clap::Args)]
pub(crate) struct ReadArgs {
    /// Pasta a varrer.
    #[arg(value_name = "PASTA")]
    pub(crate) path: PathBuf,
    #[command(flatten)]
    pub(crate) how: HowArgs,
}

/// Como ler o disco.
#[derive(Debug, clap::Args)]
pub(crate) struct HowArgs {
    /// Quantas threads leem o disco, até 32 [padrão: duas por núcleo].
    #[arg(long, value_name = "N")]
    pub(crate) threads: Option<NonZeroUsize>,
    /// Como varrer.
    #[arg(long, value_enum, value_name = "MOTOR", default_value_t)]
    pub(crate) engine: EngineArg,
    /// Pede permissão ao Windows para ler a MFT, se for preciso. Só vale para um
    /// disco inteiro, ou com `--engine mft`.
    #[arg(long)]
    pub(crate) elevate: bool,
    /// Pasta que não deve ser lida. Pode aparecer mais de uma vez.
    #[arg(long, value_name = "PASTA")]
    pub(crate) ignore: Vec<PathBuf>,
}

#[derive(Debug, clap::Args)]
pub(crate) struct ScanArgs {
    #[command(flatten)]
    pub(crate) read: ReadArgs,
    /// Mostra o resultado em JSON.
    #[arg(long)]
    pub(crate) json: bool,
    /// Quantos itens mostrar.
    #[arg(long, value_name = "N", default_value_t = 20)]
    pub(crate) top: usize,
}

#[derive(Debug, clap::Args)]
pub(crate) struct SearchArgs {
    #[command(flatten)]
    pub(crate) read: ReadArgs,
    /// Palavras do nome, em qualquer ordem. Maiúsculas e acentos não importam.
    #[arg(value_name = "NOME")]
    pub(crate) name: Vec<String>,
    /// Só este tipo de arquivo.
    #[arg(long, value_enum, value_name = "TIPO")]
    pub(crate) kind: Option<KindArg>,
    /// Só o que ocupa mais que isto, como 500MB ou 1,5GB.
    #[arg(long, value_name = "TAMANHO", value_parser = size)]
    pub(crate) larger_than: Option<ByteSize>,
    /// Só o que não muda há mais dias que isto.
    #[arg(long, value_name = "DIAS", conflicts_with = "age")]
    pub(crate) unchanged_for: Option<u32>,
    /// Só uma faixa de idade.
    #[arg(long, value_enum, value_name = "FAIXA")]
    pub(crate) age: Option<AgeArg>,
    /// Escreve uma planilha CSV.
    #[arg(long, group = "format")]
    pub(crate) csv: bool,
    /// Escreve em JSON.
    #[arg(long, group = "format")]
    pub(crate) json: bool,
    /// Grava a planilha ou o JSON neste arquivo, no lugar da tela.
    #[arg(long, value_name = "ARQUIVO", requires = "format")]
    pub(crate) output: Option<PathBuf>,
    /// Quantos arquivos mostrar [padrão: 20 na tela, todos em CSV e JSON].
    #[arg(long, value_name = "N")]
    pub(crate) top: Option<usize>,
}

#[derive(Debug, clap::Args)]
pub(crate) struct SaveArgs {
    #[command(flatten)]
    pub(crate) read: ReadArgs,
    /// Salva neste arquivo, no lugar da pasta de leituras do Hectare.
    #[arg(long, value_name = "ARQUIVO")]
    pub(crate) output: Option<PathBuf>,
}

#[derive(Debug, clap::Args)]
pub(crate) struct DiffArgs {
    /// Leitura salva mais antiga.
    #[arg(value_name = "ANTES")]
    pub(crate) before: PathBuf,
    /// Leitura salva mais nova. Sem ela, a mesma pasta é lida agora.
    #[arg(value_name = "DEPOIS")]
    pub(crate) after: Option<PathBuf>,
    #[command(flatten)]
    pub(crate) how: HowArgs,
    /// Escreve uma planilha CSV.
    #[arg(long, group = "format")]
    pub(crate) csv: bool,
    /// Escreve em JSON.
    #[arg(long, group = "format")]
    pub(crate) json: bool,
    /// Grava a planilha ou o JSON neste arquivo, no lugar da tela.
    #[arg(long, value_name = "ARQUIVO", requires = "format")]
    pub(crate) output: Option<PathBuf>,
    /// Quantos arquivos mostrar [padrão: 20 na tela, todos em CSV e JSON].
    #[arg(long, value_name = "N")]
    pub(crate) top: Option<usize>,
}

impl SearchArgs {
    pub(crate) fn filter(&self) -> Filter {
        let older = self.unchanged_for.map(AgeFilter::OlderThan);
        let within = self.age.map(|age| AgeFilter::Within(age.into()));
        Filter {
            name: self.name.join(" "),
            kind: self.kind.map(Into::into),
            larger_than: self.larger_than,
            age: older.or(within),
            // A pasta é a que foi varrida.
            folder: ItemPath::root(),
        }
    }
}

/// Lê um tamanho como `500`, `500MB` ou `1,5 gb`.
fn size(text: &str) -> Result<ByteSize, String> {
    const UNITS: [(&str, Unit); 6] = [
        ("", Unit::Bytes),
        ("B", Unit::Bytes),
        ("KB", Unit::Kilobytes),
        ("MB", Unit::Megabytes),
        ("GB", Unit::Gigabytes),
        ("TB", Unit::Terabytes),
    ];
    let start = text.find(|letter: char| letter.is_ascii_alphabetic());
    let (number, name) = text.split_at(start.unwrap_or(text.len()));
    let unit = UNITS
        .iter()
        .find(|(symbol, _)| name.eq_ignore_ascii_case(symbol));
    let number = number.trim().replace(',', ".");
    let is_number = number.starts_with(|digit: char| digit.is_ascii_digit());
    let bytes = match (unit, number.parse::<f64>()) {
        (Some((_, unit)), Ok(number)) if is_number => number * unit.bytes() as f64,
        _ => return Err("use um número com B, KB, MB, GB ou TB, como 500MB".to_owned()),
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "não é negativo, e um valor enorme vira o maior possível"
    )]
    Ok(ByteSize::new(bytes as u64))
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum KindArg {
    /// Vídeos.
    Video,
    /// Imagens.
    Image,
    /// Áudio.
    Audio,
    /// Documentos.
    Document,
    /// Compactados.
    Archive,
    /// Programas.
    Program,
    /// Código.
    Code,
    /// Outros.
    Other,
}

impl From<KindArg> for FileKind {
    fn from(kind: KindArg) -> Self {
        match kind {
            KindArg::Video => Self::Video,
            KindArg::Image => Self::Image,
            KindArg::Audio => Self::Audio,
            KindArg::Document => Self::Document,
            KindArg::Archive => Self::Archive,
            KindArg::Program => Self::Program,
            KindArg::Code => Self::Code,
            KindArg::Other => Self::Other,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum AgeArg {
    /// Mudou nos últimos 30 dias.
    Month,
    /// De um a seis meses.
    HalfYear,
    /// De seis meses a um ano.
    Year,
    /// De um a dois anos.
    TwoYears,
    /// Há mais de dois anos.
    Older,
}

impl From<AgeArg> for Age {
    fn from(age: AgeArg) -> Self {
        match age {
            AgeArg::Month => Self::Month,
            AgeArg::HalfYear => Self::HalfYear,
            AgeArg::Year => Self::Year,
            AgeArg::TwoYears => Self::TwoYears,
            AgeArg::Older => Self::Older,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, ValueEnum)]
pub(crate) enum EngineArg {
    /// A MFT em um disco NTFS inteiro, se houver permissão. Senão, `folders`.
    #[default]
    Auto,
    /// Pasta por pasta.
    Folders,
    /// A tabela de arquivos do NTFS, lida direto do disco. Exige administrador.
    Mft,
}

impl From<EngineArg> for Engine {
    fn from(engine: EngineArg) -> Self {
        match engine {
            EngineArg::Auto => Self::Auto,
            EngineArg::Folders => Self::Folders,
            EngineArg::Mft => Self::Mft,
        }
    }
}
