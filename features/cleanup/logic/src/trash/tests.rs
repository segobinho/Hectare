//! A Lixeira de verdade só é usada nos computadores do GitHub.

#[cfg(windows)]
use crate::testing::link_dir;
use crate::{
    Method, Progress, Reason, run,
    testing::{Ground, guard},
};

fn trash(ground: &Ground, items: &[&str]) -> Vec<crate::Outcome> {
    let plan = ground.plan(items);
    run(plan, Method::Trash, &guard(), &Progress::default())
}

#[test]
fn a_changed_folder_never_reaches_the_bin() {
    let ground = Ground::new(&["a/1"]);
    let plan = ground.plan(&["a"]);
    ground.write("a/2", "novo");
    let outcomes = run(plan, Method::Trash, &guard(), &Progress::default());
    assert_eq!(outcomes[0].reason, Some(Reason::Changed));
    assert_eq!(ground.list().len(), 3);
}

#[test]
#[ignore = "usa a Lixeira de verdade; roda no GitHub"]
fn items_go_to_the_real_bin() {
    let ground = Ground::new(&["a/1", "a/b/2", "3", "fica"]);
    let outcomes = trash(&ground, &["a", "3"]);
    assert!(outcomes.iter().all(|o| o.is_gone() && o.reason.is_none()));
    let left: Vec<_> = ground.list().into_iter().collect();
    assert_eq!(left, ["fica"]);
}

/// O link leva ao disco de verdade, então o teste só roda onde nada se perde.
#[cfg(windows)]
#[test]
#[ignore = "aponta para um disco de verdade; roda no GitHub"]
fn a_folder_with_a_disk_inside_never_reaches_the_bin() {
    let ground = Ground::new(&["a/b/1"]);
    let disk = ground.folder.path().ancestors().last().unwrap();
    link_dir(disk, &ground.at("a/b/disco"));
    let outcomes = trash(&ground, &["a"]);
    // Sem o link, a pasta temporária é apagada como as outras.
    std::fs::remove_dir(ground.at("a/b/disco")).unwrap();
    assert_eq!(outcomes[0].reason, Some(Reason::Protected));
    assert!(ground.at("a/b/1").exists());
}
