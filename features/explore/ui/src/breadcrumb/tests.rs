use super::steps;
use gpui_kit::{AppContext as _, TestAppContext};
use hectare_core::{ItemPath, Timestamp};
use hectare_design::Language;
use hectare_session::{Place, Session};
use hectare_testkit::nested::tree;
use std::sync::Arc;

const PT: Language = Language::Portuguese;

#[gpui_kit::test]
fn an_old_reading_says_its_date(cx: &mut TestAppContext) {
    let session = cx.update(|cx| cx.new(|_| Session::default()));
    session.update(cx, |session, cx| {
        let place = Place {
            path: "/".into(),
            name: "Disco".into(),
        };
        let tree = Arc::new(tree(&[]).unwrap());
        // Ao meio-dia de Londres, o dia é o mesmo em quase todo fuso.
        let taken = Timestamp::from_unix(1_796_126_400).unwrap();
        session.show_saved(place, tree, taken, None, cx);
        let label = &steps(session, PT)[0].label;
        assert!(label.starts_with("Disco ") && label.ends_with(" 1 dez. 2026"));
    });
}

#[gpui_kit::test]
fn hides_the_middle_of_a_long_path(cx: &mut TestAppContext) {
    let session = cx.update(|cx| cx.new(|_| Session::default()));
    session.update(cx, |session, cx| {
        let labels = |session: &Session| -> Vec<_> {
            steps(session, PT)
                .into_iter()
                .map(|step| step.label)
                .collect()
        };
        assert!(labels(session).is_empty());
        let place = Place {
            path: "/".into(),
            name: "Disco".into(),
        };
        session.start(place, cx);
        assert_eq!(labels(session), ["Disco"]);
        let mut folder = ItemPath::root();
        for name in ["a", "b", "c", "d"] {
            folder = folder.child(name.as_bytes());
        }
        session.enter(folder.parent().unwrap().parent().unwrap(), cx);
        assert_eq!(labels(session), ["Disco", "a", "b"]);
        session.enter(folder.clone(), cx);
        assert_eq!(labels(session), ["Disco", "…", "c", "d"]);
        // O "…" leva à mais próxima das escondidas.
        let hidden = folder.parent().unwrap().parent();
        assert_eq!(Some(&steps(session, PT)[1].folder), hidden.as_ref());
    });
}
