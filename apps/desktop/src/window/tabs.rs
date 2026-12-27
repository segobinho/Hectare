//! A linha das abas, com os botões da tela atual à direita.

use super::{Main, Page};
use gpui_kit::{Context, Div, ParentElement as _, Styled as _, component::h_flex, div};
use hectare_analyze_ui::AnalyzeTab;
use hectare_design::{
    ActiveDesign as _, Part, Space,
    components::{TabState, tab},
};
use hectare_explore_ui::chart_controls;
use hectare_snapshot_ui::view_controls;
use rust_i18n::t;

impl Main {
    pub(super) fn tabs(&self, cx: &mut Context<'_, Self>) -> Div {
        let design = cx.design();
        let language = design.look.language;
        let errors = match self.reader.read(cx).issue_count() {
            0 => t!("tab.issues"),
            count => t!("tab.issues_count", count = language.count(count)),
        };
        let row = h_flex()
            .w_full()
            .flex_shrink_0()
            .h(design.part(Part::Tabs))
            .px(design.space(Space::Small))
            .border_b_1()
            .border_color(design.colors.divider);
        let analyses = [
            ("tab-search", t!("tab.search"), AnalyzeTab::Search),
            ("tab-largest", t!("tab.largest"), AnalyzeTab::Largest),
            ("tab-kinds", t!("tab.kinds"), AnalyzeTab::Kinds),
            ("tab-ages", t!("tab.ages"), AnalyzeTab::Ages),
        ];
        let (shown, can_analyze) = (self.analyzer.read(cx).tab(), self.can_analyze(cx));
        let analyses = analyses.map(|(id, label, page)| {
            let state = match shown {
                Some(shown) if shown == page => TabState::Active,
                _ if can_analyze => TabState::Idle,
                _ => TabState::Disabled,
            };
            let show = cx.listener(move |this, _, window, cx| this.analyze(page, window, cx));
            tab(id, label, state, show, cx)
        });
        let page_tab = |id, label, page| {
            let state = if page == self.page {
                TabState::Active
            } else {
                TabState::Idle
            };
            let show = cx.listener(move |this, _, window, cx| this.show(page, window, cx));
            tab(id, label, state, show, cx)
        };
        let explore = page_tab("tab-explore", t!("tab.explore"), Page::Explore);
        let issues = page_tab("tab-issues", errors, Page::Issues);
        // Uma leitura salva também pode ser comparada com outra.
        let compare_state = match self.page {
            Page::Compare => TabState::Active,
            _ if can_analyze => TabState::Idle,
            _ => TabState::Disabled,
        };
        let show = cx.listener(|this, _, window, cx| this.show(Page::Compare, window, cx));
        let compare = tab("tab-compare", t!("tab.compare"), compare_state, show, cx);
        let controls = match self.page {
            Page::Explore => Some(chart_controls(&self.explorer, cx)),
            Page::Compare => view_controls(&self.comparer, cx),
            _ => None,
        };
        row.child(explore)
            .children(analyses)
            .child(issues)
            .child(compare)
            .child(div().flex_1())
            .children(controls)
    }
}
