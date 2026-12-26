//! Troca de idioma. Fica em um programa de teste só dela, porque o idioma vale
//! para o processo inteiro e atrapalharia os testes que rodam ao mesmo tempo.

#![cfg(windows)]

use gpui_kit::{AppContext as _, SharedString, TestAppContext};
use hectare_design::{Design, Language, Library, Look};
use hectare_scan_ui::{Reader, ReadingPreferences};
use hectare_session::{Place, Session};

#[gpui_kit::test]
fn the_name_of_the_drive_follows_the_language(cx: &mut TestAppContext) {
    let (session, _reader) = cx.update(|cx| {
        gpui_kit::init(cx);
        let look = Look {
            language: Language::Portuguese,
            ..Look::default()
        };
        Design::apply(look, Library::load(None), cx);
        let session = cx.new(|_| Session::default());
        let preferences = ReadingPreferences::default();
        let reader = cx.new(|cx| Reader::new(session.clone(), preferences, cx));
        session.update(cx, |session, cx| {
            let place = Place {
                path: "Q:\\".into(),
                name: "Disco Q:".into(),
            };
            session.start(place, cx);
        });
        (session, reader)
    });
    cx.update(|cx| Design::change(cx, |look| look.language = Language::English));
    cx.run_until_parked();
    let name = session.read_with(cx, |session, _| {
        session.place().map(|place| place.name.clone())
    });
    assert_eq!(name, Some(SharedString::from("Drive Q:")));
}
