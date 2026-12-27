//! O que entra na lista e o que fica de fora.

use super::{Cleaner, Refused};
use gpui_kit::Context;
use hectare_core::ItemPath;
use hectare_design::ActiveDesign as _;
use hectare_ops::{Guard, Target};
use hectare_session::{Content, Listed};
use rust_i18n::t;
use std::collections::HashSet;

impl Cleaner {
    /// Põe itens na lista. Os protegidos ficam de fora, e um aviso diz por quê.
    pub fn add(&mut self, items: &[ItemPath], cx: &mut Context<'_, Self>) {
        let session = self.session.read(cx);
        let (true, Content::Ready(tree), Some(place)) =
            (session.can_clean(), session.content(), session.place())
        else {
            return;
        };
        self.refused = None;
        let targets = Target::all(tree, &place.path, &tree.find_all(items));
        let Ok(guard) = Guard::new(&self.own) else {
            self.refuse_all(cx);
            return;
        };
        let refusals = guard.refusals(&targets);
        self.refused = match &refusals[..] {
            [] => None,
            [only] => Some(Refused {
                title: {
                    let path = session.full_path(&only.item).unwrap_or_default();
                    t!("refused.one", path = path).into()
                },
                detail: if only.contents_may_leave {
                    t!("refused.folder").into()
                } else {
                    t!("refused.system").into()
                },
            }),
            many => Some(Refused {
                title: {
                    let count = cx.design().look.language.count(many.len() as u64);
                    t!("refused.many", count = count).into()
                },
                detail: t!("refused.many_detail").into(),
            }),
        };
        let refused: HashSet<_> = refusals.iter().map(|refusal| &refusal.item).collect();
        let accepted: Vec<_> = items
            .iter()
            .filter(|item| !refused.contains(item))
            .cloned()
            .collect();
        self.session
            .update(cx, |session, cx| session.add_to_cleanup(accepted, cx));
        cx.notify();
    }

    /// Sem saber o que proteger, nada entra e nada sai.
    pub(super) fn refuse_all(&mut self, cx: &mut Context<'_, Self>) {
        self.refused = Some(Refused {
            title: t!("refused.unknown").into(),
            detail: t!("refused.unknown_detail").into(),
        });
        cx.notify();
    }

    pub(crate) fn close_notice(&mut self, cx: &mut Context<'_, Self>) {
        self.refused = None;
        cx.notify();
    }

    /// Põe um item na lista ou, se já estiver nela, tira.
    pub fn toggle(&mut self, item: &ItemPath, cx: &mut Context<'_, Self>) {
        match self.session.read(cx).cleanup().status(item) {
            Listed::No => self.add(std::slice::from_ref(item), cx),
            Listed::Yes => self
                .session
                .update(cx, |session, cx| session.remove_from_cleanup(item, cx)),
            // Só sai junto com a pasta.
            Listed::Inside => {}
        }
    }
}
