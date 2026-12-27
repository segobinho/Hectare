//! O que está aberto no Hectare: a árvore, a pasta atual e a seleção.
//!
//! As fatias não se conhecem. Cada uma lê e altera a [`Session`], e as outras
//! acompanham.

mod cleanup;
mod navigation;
mod session;

pub use cleanup::{
    AddToCleanup, CleanupList, Listed, OpenCleanup, RevealItem, ToggleCleanup, ToggleSelected,
};
pub use navigation::{CopyPath, Deselect, EnterFolder, LeaveFolder, ShowReadings, copy_path};
pub use session::{Content, DiskSpace, Place, Reading, Session, Sort};
