//! O resultado da limpeza.

use crate::{
    check::Cleaned,
    rows::{Row, rows},
};
use gpui_kit::SharedString;
use hectare_core::{ByteSize, Tree};
use hectare_ops::{Method, Reason};
use rust_i18n::t;
use std::collections::HashMap;

/// O que a tela mostra no fim.
#[derive(Debug)]
pub(crate) struct Report {
    pub method: Method,
    /// Itens que saíram inteiros.
    pub gone: usize,
    /// Itens que alguém já tinha apagado.
    pub missing: usize,
    pub freed: ByteSize,
    /// Quantos itens ficaram, no todo ou em parte.
    pub left: usize,
    /// Pastas que ficaram, mas perderam parte do que tinham.
    pub partial: usize,
}

impl Report {
    /// Resume uma limpeza. As linhas são do que ficou, com o motivo.
    pub(crate) fn new(cleaned: &Cleaned, method: Method) -> (Self, Vec<Row>) {
        let mut report = Self {
            method,
            gone: 0,
            missing: 0,
            freed: cleaned.freed,
            left: 0,
            partial: 0,
        };
        let mut reasons = HashMap::new();
        for outcome in &cleaned.outcomes {
            match outcome.reason {
                Some(Reason::Missing) if outcome.is_gone() => report.missing += 1,
                Some(reason) => {
                    reasons.insert(outcome.item.clone(), reason);
                    report.partial += usize::from(!outcome.gone.is_empty());
                }
                None => report.gone += 1,
            }
        }
        report.left = reasons.len();
        let items: Vec<_> = reasons.keys().cloned().collect();
        let tree: &Tree = cleaned.new.as_ref().unwrap_or(&cleaned.old);
        let mut rows = rows(tree, &items);
        for row in &mut rows {
            row.reason = reasons.get(&row.item).copied();
        }
        (report, rows)
    }
}

/// Por que um item ficou, em poucas palavras.
pub(crate) fn reason_text(reason: Reason) -> SharedString {
    match reason {
        Reason::Protected => t!("reason.protected").into(),
        Reason::Changed => t!("reason.changed").into(),
        Reason::Missing => t!("reason.missing").into(),
        Reason::InUse => t!("reason.in_use").into(),
        Reason::Denied => t!("reason.denied").into(),
        Reason::TooBigForTrash => t!("reason.too_big").into(),
        Reason::NoTrash => t!("reason.no_trash").into(),
        Reason::BadNameForTrash => t!("reason.bad_name").into(),
        Reason::Stopped => t!("reason.stopped").into(),
        Reason::Failed(code) => t!("reason.failed", code = code).into(),
    }
}
