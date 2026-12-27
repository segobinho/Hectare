//! Troca de idioma. Fica em um programa de teste só dela, porque o idioma vale
//! para o processo inteiro e atrapalharia os testes que rodam ao mesmo tempo.

#![expect(
    clippy::unwrap_used,
    reason = "em um teste, um erro inesperado deve parar tudo"
)]

use gpui_kit::{AppContext as _, TestAppContext, VisualTestContext, test::TestWindowExt as _};
use hectare_core::Timestamp;
use hectare_design::{Design, Language, Look};
use hectare_snapshot::{Details, Library, VolumeInfo};
use hectare_snapshot_ui::{Links, SavedPage, Shelf};
use hectare_testkit::nested::{self, file};
use jiff::tz::TimeZone;
use std::rc::Rc;

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..4 {
        cx.run_until_parked();
        cx.update(|window, cx| window.render_frame(cx));
    }
}

fn label(cx: &mut VisualTestContext) -> String {
    cx.update(|window, _| {
        let button = window.find(("remove-saved", 0_usize));
        button.label().unwrap().to_owned()
    })
}

#[gpui_kit::test]
fn changing_the_language_translates_the_screen(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let look = Look {
            language: Language::Portuguese,
            ..Look::default()
        };
        Design::apply(look, hectare_design::Library::load(None), cx);
    });
    let folder = tempfile::tempdir().unwrap();
    let library = Library::new(folder.path().to_owned());
    let details = Details {
        // Meio-dia: o dia é o mesmo em quase todos os fusos.
        taken: Timestamp::from_unix(1_796_126_400).unwrap(),
        volume: VolumeInfo::default(),
    };
    let tree = nested::tree(&[file("a", 1)]).unwrap();
    library.add(&tree, details, &TimeZone::UTC).unwrap();
    let (_page, cx) = cx.add_window_view(|_, cx| {
        let links = Links {
            library: Some(library),
            volume: |_| None,
            name: |_| "Dados".into(),
            date: Rc::new(|_| Timestamp::from_unix(0).unwrap()),
        };
        let shelf = cx.new(|cx| Shelf::new(links, cx));
        SavedPage::new(shelf, cx)
    });
    cx.executor().allow_parking();
    settle(cx);
    let portuguese = label(cx);
    cx.update(|_, cx| Design::change(cx, |look| look.language = Language::English));
    settle(cx);
    let english = label(cx);
    assert!(portuguese.starts_with("Excluir"), "{portuguese}");
    assert!(portuguese.contains("dez."), "{portuguese}");
    assert!(english.starts_with("Delete"), "{english}");
    assert!(english.contains("Dec"), "{english}");
}
