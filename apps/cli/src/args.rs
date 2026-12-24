//! Opções da linha de comando.

use clap::{Parser, Subcommand};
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
    /// Quantos itens mostrar.
    #[arg(long, value_name = "N", default_value_t = 20)]
    pub(crate) top: usize,
}
