//! Avisos sobre a leitura, acima da tabela.

use crate::{
    Reader,
    reader::{Failure, FailureReason, Following},
};
use gpui_kit::{App, Div, Entity, assets::IconName};
use hectare_design::components::{Tone, button, notice_band};
use hectare_scan::FallbackReason;
use rust_i18n::t;
use std::borrow::Cow;

/// O que um aviso diz e o que o botão dele faz.
struct Notice {
    tone: Tone,
    icon: IconName,
    title: Cow<'static, str>,
    detail: Cow<'static, str>,
    action: Action,
}

#[derive(Clone, Copy)]
enum Action {
    ReadAgain,
    TryAgain,
    Close,
}

/// Mostra o aviso mais importante da última leitura, se houver.
pub fn reading_notice(reader: &Entity<Reader>, cx: &App) -> Option<Div> {
    let notice = notice(reader.read(cx))?;
    let (id, label) = match notice.action {
        Action::ReadAgain => ("notice-read-again", t!("action.read_again")),
        Action::TryAgain => ("notice-try-again", t!("action.try_again")),
        Action::Close => ("notice-close", t!("action.close")),
    };
    let reader = reader.clone();
    let action = button(id, label, cx).on_click(move |_, _, cx| {
        reader.update(cx, |reader, cx| match notice.action {
            Action::ReadAgain | Action::TryAgain => reader.read_again(cx),
            Action::Close => reader.close_notice(cx),
        });
    });
    let (title, detail) = (notice.title, notice.detail);
    Some(notice_band(
        notice.tone,
        notice.icon,
        title,
        detail,
        action,
        cx,
    ))
}

fn notice(reader: &Reader) -> Option<Notice> {
    if let Some(failure) = reader.failure() {
        return Some(failed(failure));
    }
    if reader.was_cancelled() {
        return Some(Notice {
            tone: Tone::Warning,
            icon: IconName::TriangleAlert,
            title: t!("notice.cancelled"),
            detail: t!("notice.cancelled_detail"),
            action: Action::ReadAgain,
        });
    }
    match reader.following() {
        Following::Paused => {
            return Some(Notice {
                tone: Tone::Warning,
                icon: IconName::ClockAlert,
                title: t!("live.changed"),
                detail: t!("live.changed_detail"),
                action: Action::ReadAgain,
            });
        }
        Following::Lost { is_disk } => {
            let (title, detail) = if is_disk {
                (t!("live.disk_gone"), t!("live.disk_gone_detail"))
            } else {
                (t!("live.folder_gone"), t!("live.folder_gone_detail"))
            };
            return Some(Notice {
                tone: Tone::Danger,
                icon: IconName::Unplug,
                title,
                detail,
                action: Action::TryAgain,
            });
        }
        Following::Off | Following::On => {}
    }
    if reader.is_notice_closed() {
        return None;
    }
    let outcome = reader.outcome()?;
    let (title, detail) = match outcome.fallback? {
        FallbackReason::Refused => (t!("notice.refused"), t!("notice.refused_detail")),
        FallbackReason::Helper(_) | FallbackReason::Read(_) | FallbackReason::Inconsistent => {
            (t!("notice.slow"), t!("notice.slow_detail"))
        }
        // Era o esperado: o disco não é NTFS ou a leitura rápida está desligada.
        FallbackReason::Unsupported | FallbackReason::NotNtfs | FallbackReason::Denied => {
            return None;
        }
    };
    Some(Notice {
        tone: Tone::Neutral,
        icon: IconName::Info,
        title,
        detail,
        action: Action::Close,
    })
}

fn failed(failure: &Failure) -> Notice {
    let path = failure.path.display();
    let detail = match failure.reason {
        FailureReason::Missing => t!("failure.missing"),
        FailureReason::Denied => t!("failure.denied"),
        FailureReason::NotFolder => t!("failure.not_folder"),
        FailureReason::TooManyItems => t!("failure.too_many"),
        FailureReason::Other => t!("failure.other"),
    };
    Notice {
        tone: Tone::Danger,
        icon: IconName::Unplug,
        title: t!("failure.title", path = path),
        detail,
        action: Action::TryAgain,
    }
}
