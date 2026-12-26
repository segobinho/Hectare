use super::{Corner, Design, Look, Part, TextSize, Zoom};
use crate::{
    ActiveDesign as _, Language, Library, Mode,
    components::{button, segmented},
    load_fonts,
};
use gpui_kit::{
    AppContext as _, Context, IntoElement, ParentElement as _, Render, TestAppContext, Window,
    component::{ActiveTheme as _, Root},
    div, px,
    test::{TestQueryExt as _, TestWindowExt as _},
};

fn look() -> Look {
    Look {
        theme: "aerial".into(),
        mode: Mode::Dark,
        zoom: Zoom::Normal,
        language: Language::Portuguese,
        animations: None,
    }
}

fn start(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        load_fonts(cx).unwrap();
        Design::apply(look(), Library::load(None), cx);
    });
}

#[gpui_kit::test]
fn changing_the_look_reaches_the_ready_made_components(cx: &mut TestAppContext) {
    start(cx);
    cx.update(|cx| {
        assert_eq!(cx.theme().primary, cx.design().colors.accent);
        // Vinda de um arquivo do `gpui-kit`, esta cor ficaria translúcida.
        assert_eq!(cx.theme().table_active, cx.design().colors.selection);
        let dark = cx.design().colors.background;
        Design::change(cx, |look| look.mode = Mode::Light);
        assert_ne!(cx.design().colors.background, dark);
        assert_eq!(cx.theme().background, cx.design().colors.background);
        Design::change(cx, |look| look.theme = "blueprint".into());
        assert_eq!(cx.theme().font_family.as_ref(), "IBM Plex Sans");
        assert_eq!(cx.theme().radius, px(0.));
    });
}

#[gpui_kit::test]
fn an_unknown_theme_falls_back_to_the_default(cx: &mut TestAppContext) {
    start(cx);
    cx.update(|cx| {
        Design::change(cx, |look| look.theme = "sumiu".into());
        assert_eq!(cx.design().font.as_ref(), "Figtree");
        // A escolha fica guardada: o arquivo pode voltar.
        assert_eq!(cx.design().look.theme, "sumiu");
    });
}

#[gpui_kit::test]
fn sizes_follow_the_text_size_and_the_theme(cx: &mut TestAppContext) {
    start(cx);
    cx.update(|cx| {
        assert_eq!(cx.design().part(Part::Row), px(30.));
        assert_eq!(cx.design().corner(Corner::Control), px(7.));
        Design::change(cx, |look| look.zoom = Zoom::Large);
        assert_eq!(cx.design().part(Part::Row), px(35.));
        assert_eq!(cx.design().text(TextSize::Body), px(13. * 1.15));
        Design::change(cx, |look| look.theme = "contrast".into());
        assert_eq!(cx.design().part(Part::Row), px(41.));
    });
}

#[gpui_kit::test]
fn a_theme_with_a_new_error_stays_in_use(cx: &mut TestAppContext) {
    start(cx);
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("meu.json");
    let good = include_str!("../../assets/themes/graphite.json");
    let load = || Library::load(Some(folder.path()));
    std::fs::write(&file, good).unwrap();
    cx.update(|cx| {
        Design::reload(load(), cx);
        Design::change(cx, |look| look.theme = "meu".into());
        let before = cx.design().colors.accent;
        std::fs::write(&file, "{").unwrap();
        Design::reload(load(), cx);
        assert_eq!(cx.design().colors.accent, before);
        assert_eq!(cx.design().library().failures.len(), 1);
        // Apagar o arquivo é diferente: o tema deixa de existir.
        std::fs::remove_file(&file).unwrap();
        Design::reload(load(), cx);
        assert_ne!(cx.design().colors.accent, before);
    });
}

struct Choices {
    chosen: usize,
    changes: usize,
}

impl Render for Choices {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let this = cx.entity();
        let options = ["a", "b"].into_iter().enumerate();
        div().child(button("outro", "Outro", cx)).child(segmented(
            options.map(|(index, name)| (index, name.into(), name.into())),
            self.chosen,
            move |value, _, cx| {
                this.update(cx, |this, cx| {
                    this.chosen = value;
                    this.changes += 1;
                    cx.notify();
                });
            },
            cx,
        ))
    }
}

#[gpui_kit::test]
fn a_group_of_options_works_with_mouse_and_keyboard(cx: &mut TestAppContext) {
    start(cx);
    // Quem move o foco com Tab é a raiz da janela.
    let (root, cx) = cx.add_window_view(|window, cx| {
        let choices = cx.new(|_| Choices {
            chosen: 0,
            changes: 0,
        });
        Root::new(choices, window, cx)
    });
    let view = root.read_with(cx, |root, _| root.view().clone());
    let view = view.downcast::<Choices>().unwrap();
    cx.update(|window, cx| {
        window.render_frame(cx);
        window.click("b", cx);
        window.click("b", cx);
        assert_eq!((view.read(cx).chosen, view.read(cx).changes), (1, 1));
        assert_eq!(window.find_by_label("b").selected(), Some(true));
        // O clique não leva o foco: a primeira parada é "outro".
        window.press("tab", cx);
        window.press("tab", cx);
        window.press("space", cx);
        assert_eq!((view.read(cx).chosen, view.read(cx).changes), (0, 2));
    });
}
