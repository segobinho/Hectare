use super::steps;
use gpui_kit::{AppContext as _, TestAppContext};
use hectare_core::ItemPath;
use hectare_session::{Place, Session};

#[gpui_kit::test]
fn hides_the_middle_of_a_long_path(cx: &mut TestAppContext) {
    let session = cx.update(|cx| cx.new(|_| Session::default()));
    session.update(cx, |session, cx| {
        let labels = |session: &Session| -> Vec<_> {
            steps(session).into_iter().map(|step| step.label).collect()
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
        assert_eq!(Some(&steps(session)[1].folder), hidden.as_ref());
    });
}
