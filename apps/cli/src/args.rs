//! Opções da linha de comando.

use clap::{Parser, Subcommand, ValueEnum};
use hectare_scan::Engine;
use std::{num::NonZeroUsize, path::PathBuf};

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
    /// Lista os discos que podem ser varridos.
    Volumes(VolumesArgs),
}

#[derive(Debug, clap::Args)]
pub(crate) struct VolumesArgs {
    /// Mostra o resultado em JSON.
    #[arg(long)]
    pub(crate) json: bool,
}

#[derive(Debug, clap::Args)]
pub(crate) struct ScanArgs {
    /// Pasta a varrer.
    #[arg(value_name = "PASTA")]
    pub(crate) path: PathBuf,
    /// Mostra o resultado em JSON.
    #[arg(long)]
    pub(crate) json: bool,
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
    /// Quantos itens mostrar.
    #[arg(long, value_name = "N", default_value_t = 20)]
    pub(crate) top: usize,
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
