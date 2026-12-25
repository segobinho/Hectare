//! Varredura de pastas do Hectare.
//!
//! [`scan`] lê uma pasta inteira em paralelo e devolve a árvore com os totais.
//! Quem chama acompanha e cancela por meio de um [`Control`].

mod engine;
#[cfg(any(windows, test, fuzzing))]
mod helper;
mod issue;
#[cfg(any(windows, test, fuzzing))]
mod mft;
mod options;
mod progress;
mod sys;
mod volume;
mod walker;
mod worker;

pub use engine::{Engine, FallbackReason, UsedEngine};
pub use issue::{Issue, IssueKind, Issues, Operation};
pub use options::Options;
pub use progress::{Control, Progress};
pub use volume::{Media, Volume, volumes};

use hectare_core::{Tree, TreeError};
use std::{
    fs::{self, Metadata},
    io,
    path::{Path, PathBuf},
    process::ExitCode,
};
use sys::{DirReader, portable::PortableReader};
use thiserror::Error;

/// Resultado de uma varredura.
#[derive(Debug)]
pub struct Scan {
    /// Árvore com os totais.
    pub tree: Tree,
    /// O que não pôde ser lido.
    pub issues: Issues,
    /// O que não é exato neste sistema.
    pub estimates: Estimates,
    /// A varredura foi cancelada, e a árvore só tem o que já tinha sido lido.
    pub cancelled: bool,
    /// Como a varredura foi feita.
    pub engine: UsedEngine,
    /// Por que a MFT não foi usada, quando era o caso de usar.
    pub fallback: Option<FallbackReason>,
}

/// Valores que o sistema não informou com exatidão.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Estimates {
    /// O tamanho em disco foi calculado a partir do tamanho lógico.
    pub disk: bool,
    /// Um arquivo com vários nomes pode ter sido contado mais de uma vez.
    pub hard_links: bool,
}

/// Motivo pelo qual a varredura não produziu uma árvore.
#[derive(Debug, Error)]
pub enum ScanError {
    /// A pasta escolhida não pôde ser aberta.
    #[error("não foi possível abrir {}", path.display())]
    Root {
        /// Pasta escolhida.
        path: PathBuf,
        /// Resposta do sistema.
        source: io::Error,
    },
    /// O caminho escolhido existe, mas não é uma pasta.
    #[error("{} não é uma pasta", .0.display())]
    NotADir(PathBuf),
    /// O sistema não permitiu criar threads.
    #[error("não foi possível iniciar a varredura")]
    Threads(#[source] io::Error),
    /// A árvore passou de um dos limites.
    #[error(transparent)]
    Tree(#[from] TreeError),
}

/// Varre `root` e tudo que está dentro dela, no mesmo volume.
///
/// Bloqueia até terminar ou até [`Control::cancel`]. Links e outros volumes
/// aparecem na árvore, mas não são seguidos. Se a própria `root` for um link,
/// a varredura usa o destino dela.
///
/// # Errors
///
/// Falha se a raiz não puder ser aberta, se não for uma pasta ou se a árvore
/// passar dos limites. Problemas em qualquer outro item ficam em
/// [`Scan::issues`].
pub fn scan(root: &Path, options: &Options, control: &Control) -> Result<Scan, ScanError> {
    let fail = |source| ScanError::Root {
        path: root.to_path_buf(),
        source,
    };
    let shown = std::path::absolute(root).map_err(fail)?;
    let opened = sys::path::for_system(&shown);
    let metadata = fs::metadata(&opened).map_err(fail)?;
    if !metadata.is_dir() {
        return Err(ScanError::NotADir(root.to_path_buf()));
    }
    // Abre agora para que a falha na raiz seja um erro, e não um problema.
    fs::read_dir(&opened).map_err(fail)?;

    let threads = options.thread_count();
    let paths = (&*shown, &*opened);
    let mut fallback = None;
    #[cfg(windows)]
    match engine::scan_mft(options, paths, control) {
        Ok(Some((tree, issues))) => {
            return Ok(Scan {
                tree,
                issues,
                estimates: Estimates::default(),
                cancelled: control.is_cancelled(),
                engine: UsedEngine::Mft,
                fallback: None,
            });
        }
        Ok(None) => {}
        Err(reason) => fallback = Some(reason),
    }
    #[cfg(not(windows))]
    if options.engine == Engine::Mft {
        fallback = Some(FallbackReason::Unsupported);
    }
    let mut scan = scan_folders(paths, &metadata, threads, control)?;
    scan.fallback = fallback;
    Ok(scan)
}

/// Trata bytes quaisquer como se viessem do processo auxiliar. Só existe para
/// os testes com dados aleatórios.
#[cfg(fuzzing)]
pub fn fuzz_helper(data: &[u8]) {
    helper::fuzz(data);
}

/// Faz o papel do auxiliar, se este processo foi aberto para isso.
///
/// Todo programa que usa [`Options::elevate`] precisa chamar esta função antes
/// de qualquer outra coisa. Se ela devolver um código de saída, o programa deve
/// terminar com ele.
#[must_use]
pub fn run_helper() -> Option<ExitCode> {
    #[cfg(windows)]
    return helper::run_if_asked(std::env::args_os().skip(1));
    #[cfg(not(windows))]
    None
}

/// Varre pasta por pasta, com o melhor leitor que o sistema tiver.
fn scan_folders(
    paths: (&Path, &Path),
    metadata: &Metadata,
    threads: usize,
    control: &Control,
) -> Result<Scan, ScanError> {
    #[cfg(windows)]
    if let Some(reader) = sys::windows::dir::NativeReader::new(paths.1) {
        return scan_with(&reader, paths, threads, control);
    }
    #[cfg(target_os = "linux")]
    if let Some(reader) = sys::linux::dir::NativeReader::new(paths.1) {
        return scan_with(&reader, paths, threads, control);
    }
    scan_with(&PortableReader::new(metadata), paths, threads, control)
}

fn scan_with(
    reader: &impl DirReader,
    (shown, opened): (&Path, &Path),
    threads: usize,
    control: &Control,
) -> Result<Scan, ScanError> {
    let (tree, issues) = walker::walk(reader, shown, opened, threads, control)?;
    Ok(Scan {
        tree,
        issues,
        estimates: reader.estimates(),
        cancelled: control.is_cancelled(),
        engine: UsedEngine::Folders,
        fallback: None,
    })
}
