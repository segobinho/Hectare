//! Troca de idioma. Fica em um programa de teste só dela, porque o idioma vale
//! para o processo inteiro e atrapalharia os testes que rodam ao mesmo tempo.

use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, VisualTestContext, Window, component::v_flex, test::TestWindowExt as _,
};
use hectare_analyze_ui::{AnalyzeTab, Analyzer};
use hectare_design::{Design, Language, Library, Look};
use hectare_session::{Place, Session};
use hectare_testkit::nested::{self, file};
use std::sync::Arc;

struct Screen(Entity<Analyzer>);

impl Render for Screen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let footer = self.0.read(cx).footer(cx);
        v_flex().size_full().child(self.0.clone()).child(footer)
    }
}

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| window.render_frame(cx));
    }
}

#[gpui_kit::test]
fn changing_the_language_translates_the_screen(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let look = Look {
            language: Language::Portuguese,
            ..Look::default()
        };
        Design::apply(look, Library::load(None), cx);
    });
    let (screen, cx) = cx.add_window_view(|window, cx| {
        let session = cx.new(|_| Session::default());
        session.update(cx, |session, cx| {
            let place = Place {
                path: "/dados".into(),
                name: "Dados".into(),
            };
            let reading = session.start(place, cx);
            let tree = nested::tree(&[file("a.mp4", 1), file("b.mp4", 1)]).unwrap();
            session.show_tree(reading, Arc::new(tree), cx);
        });
        let analyzer = cx.new(|cx| Analyzer::new(session, window, cx));
        analyzer.update(cx, |analyzer, cx| {
            analyzer.show(AnalyzeTab::Search, window, cx);
        });
        cx.observe(&analyzer, |_, _, cx| cx.notify()).detach();
        Screen(analyzer)
    });
    let labels = |screen: &Entity<Screen>, cx: &mut VisualTestContext| {
        let show = |tab, cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                let analyzer = screen.read(cx).0.clone();
                analyzer.update(cx, |analyzer, cx| analyzer.show(tab, window, cx));
            });
            settle(cx);
        };
        let find = |id, cx: &mut VisualTestContext| {
            cx.update(|window, _| window.find(id).label().unwrap().to_owned())
        };
        show(AnalyzeTab::Search, cx);
        let mut labels = vec![find("footer-title", cx), find("filter-kind", cx)];
        show(AnalyzeTab::Kinds, cx);
        labels.push(cx.update(|window, _| {
            let link = window.find(("see-kind", 0_usize));
            link.label().unwrap().to_owned()
        }));
        labels
    };
    let portuguese = labels(&screen, cx);
    assert_eq!(portuguese, ["2 resultados", "Tipo", "Ver arquivos: Vídeos"]);
    cx.update(|_, cx| Design::change(cx, |look| look.language = Language::English));
    settle(cx);
    let english = labels(&screen, cx);
    assert_eq!(english, ["2 results", "Type", "See files: Videos"]);
}
