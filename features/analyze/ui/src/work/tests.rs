use super::Work;
use gpui_kit::{AppContext as _, TestAppContext};
use hectare_analyze::Cancel;
use std::sync::mpsc;

#[gpui_kit::test]
fn a_dropped_work_is_told_to_stop(cx: &mut TestAppContext) {
    let view = cx.new(|_| 0);
    let (send, receive) = mpsc::channel::<Cancel>();
    let work = view.update(cx, |_, cx| {
        let work = move |cancel: &Cancel| {
            send.send(cancel.clone()).ok()?;
            Some(7)
        };
        Work::start(work, |view, answer, _| *view = answer, cx)
    });
    cx.run_until_parked();
    let cancel = receive.recv().unwrap();
    assert_eq!(view.read_with(cx, |view, _| *view), 7);
    assert!(!cancel.is_cancelled());
    drop(work);
    assert!(cancel.is_cancelled());
}
