//! Limpeza do Hectare: manda itens para a Lixeira ou os exclui de vez.
//!
//! Este crate não conhece janela e nunca apaga por conta própria. O caminho é
//! sempre o mesmo:
//!
//! 1. [`Guard`] sabe quais lugares nunca saem.
//! 2. [`prepare`] confere cada [`Target`] no disco e devolve um [`Plan`]. Nada
//!    é apagado.
//! 3. A pessoa confirma.
//! 4. [`run`] confere tudo de novo, executa o plano e devolve o que aconteceu
//!    com cada item.
//!
//! Só [`prepare`] cria um [`Plan`], então não há como apagar algo que não foi
//! conferido. Na dúvida, o item fica.

mod contents;
mod delete;
mod plan;
mod progress;
mod protect;
mod reason;
mod run;
mod sys;
mod target;
#[cfg(test)]
mod testing;
mod trash;

pub use plan::{Plan, Planned, prepare};
pub use progress::Progress;
pub use protect::{Guard, GuardError, Refusal};
pub use reason::Reason;
pub use run::{Method, Outcome, run};
pub use target::Target;
pub use trash::{has_trash, open_trash};
