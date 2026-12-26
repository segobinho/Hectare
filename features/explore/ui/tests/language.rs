//! Troca de idioma. Fica em um programa de teste só dela, porque o idioma vale
//! para o processo inteiro e atrapalharia os testes que rodam ao mesmo tempo.

use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, VisualTestContext, Window, component::v_flex, test::TestWindowExt as _,
};
use hectare_design::{Design, Language, Library, Look};
use hectare_explore_ui::{ExplorePreferences, Explorer, breadcrumb};
use hectare_session::{Place, Session};

struct Screen {
    session: Entity<Session>,
    explorer: Entity<Explorer>,
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .child(breadcrumb(&self.session, |_, _| {}, cx))
            .child(self.explorer.clone())
    }
}

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..2 {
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
    let (_, cx) = cx.add_window_view(|window, cx| {
        let session = cx.new(|_| Session::default());
        session.update(cx, |session, cx| {
            let place = Place {
                path: "/dados".into(),
                name: "Dados".into(),
            };
            session.start(place, cx);
        });
        let preferences = ExplorePreferences::default();
        let explorer = cx.new(|cx| Explorer::new(session.clone(), preferences, window, cx));
        Screen { session, explorer }
    });
    settle(cx);
    cx.update(|window, _| {
        assert_eq!(window.find("home").label(), Some("Este PC"));
        assert_eq!(window.find("sort-Size").label(), Some("Tamanho"));
        assert!(window.try_find("chart").is_some());
    });
    cx.update(|_, cx| Design::change(cx, |look| look.language = Language::English));
    settle(cx);
    cx.update(|window, _| {
        assert_eq!(window.find("home").label(), Some("This PC"));
        assert_eq!(window.find("sort-Size").label(), Some("Size"));
    });
}
