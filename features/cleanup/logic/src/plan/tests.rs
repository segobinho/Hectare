use crate::{
    Guard, Method, Progress, Reason, Target, prepare, run,
    testing::{Ground, address, delete_now, guard, link_dir},
};
use std::fs;

fn reasons(plan: &crate::Plan) -> Vec<Reason> {
    plan.refused().iter().map(|(_, reason)| *reason).collect()
}

#[test]
fn preparing_changes_nothing() {
    let ground = Ground::new(&["a/1", "a/b/2", "3"]);
    let before = ground.list();
    let plan = ground.plan(&["a", "3"]);
    assert_eq!((plan.items().len(), plan.files()), (2, 3));
    assert_eq!(plan.items()[0].bytes(), 3 + 5);
    assert_eq!(plan.refused(), []);
    assert_eq!(ground.list(), before);
}

#[test]
fn the_root_of_the_reading_never_leaves() {
    let ground = Ground::new(&["a"]);
    let tree = ground.scan();
    let root = Target::all(&tree, ground.folder.path(), &[tree.root().id()]);
    let plan = prepare(&root, &guard(), &Progress::default());
    assert_eq!(reasons(&plan), [Reason::Protected]);
}

#[test]
fn a_file_changed_since_the_reading_is_refused() {
    let ground = Ground::new(&["tamanho", "tipo", "sumiu", "igual"]);
    let targets = ground.targets(&["tamanho", "tipo", "sumiu", "igual"]);
    ground.write("tamanho", "outro tamanho");
    fs::remove_file(ground.at("tipo")).unwrap();
    fs::create_dir(ground.at("tipo")).unwrap();
    fs::remove_file(ground.at("sumiu")).unwrap();

    let plan = prepare(&targets, &guard(), &Progress::default());
    assert_eq!(
        reasons(&plan),
        [Reason::Changed, Reason::Changed, Reason::Missing]
    );
    assert_eq!(plan.items()[0].item(), &address("igual"));
}

#[test]
fn a_file_with_another_date_is_refused() {
    let ground = Ground::new(&["a"]);
    let targets = ground.targets(&["a"]);
    let file = fs::File::options()
        .write(true)
        .open(ground.at("a"))
        .unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    file.set_modified(old).unwrap();
    let plan = prepare(&targets, &guard(), &Progress::default());
    assert_eq!(reasons(&plan), [Reason::Changed]);
}

#[test]
fn a_changed_folder_shows_both_counts() {
    let ground = Ground::new(&["a/1", "a/2"]);
    let targets = ground.targets(&["a"]);
    ground.write("a/3", "novo");
    let plan = prepare(&targets, &guard(), &Progress::default());
    let folder = &plan.items()[0];
    assert_eq!((folder.files(), folder.files_before()), (3, Some(2)));
    assert_eq!(ground.plan(&["a"]).items()[0].files_before(), None);
}

#[test]
fn a_file_swapped_after_the_confirmation_stays() {
    let ground = Ground::new(&["a"]);
    let plan = ground.plan(&["a"]);
    // Mesmo nome, mesmo tamanho e mesma data, mas é outro arquivo.
    let date = fs::metadata(ground.at("a")).unwrap().modified().unwrap();
    fs::rename(ground.at("a"), ground.at("antigo")).unwrap();
    ground.write("a", "b");
    let file = fs::File::options()
        .write(true)
        .open(ground.at("a"))
        .unwrap();
    file.set_modified(date).unwrap();
    drop(file);

    let outcomes = delete_now(plan);
    assert_eq!(outcomes[0].reason, Some(Reason::Changed));
    assert!(ground.at("a").exists());
}

#[test]
fn a_folder_replaced_by_a_link_leads_nowhere() {
    let ground = Ground::new(&["a/b/1", "fora/b/1"]);
    let plan = ground.plan(&["a/b/1", "a/b"]);
    assert_eq!(plan.items().len(), 2);
    fs::rename(ground.at("a"), ground.at("antiga")).unwrap();
    link_dir(&ground.at("fora"), &ground.at("a"));

    let outcomes = delete_now(plan);
    assert!(outcomes.iter().all(|outcome| !outcome.is_gone()));
    assert!(ground.at("fora/b/1").exists());
    assert!(ground.at("antiga/b/1").exists());
}

#[test]
fn a_reading_that_passes_by_a_link_is_refused() {
    let ground = Ground::new(&["a/b/1", "fora/b/1"]);
    let targets = ground.targets(&["a/b/1", "a/b"]);
    fs::rename(ground.at("a"), ground.at("antiga")).unwrap();
    link_dir(&ground.at("fora"), &ground.at("a"));
    let plan = prepare(&targets, &guard(), &Progress::default());
    assert_eq!(reasons(&plan), [Reason::Changed, Reason::Changed]);
}

#[test]
fn protection_is_checked_again_when_running() {
    let ground = Ground::new(&["a/1"]);
    let plan = ground.plan(&["a", "a/1"]);
    let later = Guard::new(&[ground.at("a")]).unwrap();
    let outcomes = run(plan, Method::Delete, &later, &Progress::default());
    let reasons: Vec<_> = outcomes.iter().map(|outcome| outcome.reason).collect();
    assert_eq!(reasons, [Some(Reason::Protected); 2]);
    assert!(ground.at("a/1").exists());
}

#[test]
fn another_name_outside_the_reading_is_reported() {
    let ground = Ground::new(&["dentro/a", "fora/"]);
    fs::hard_link(ground.at("dentro/a"), ground.at("fora/a")).unwrap();
    let plan = ground.plan(&["dentro/a"]);
    // A leitura viu os dois nomes, e a tela já desconta o tamanho.
    assert!(!plan.items()[0].has_other_names());

    let targets = ground.targets(&["dentro/a"]);
    fs::hard_link(ground.at("dentro/a"), ground.at("fora/b")).unwrap();
    let plan = prepare(&targets, &guard(), &Progress::default());
    assert!(plan.items()[0].has_other_names());
}

#[test]
fn stopping_refuses_the_rest() {
    let ground = Ground::new(&["a/1", "b"]);
    let targets = ground.targets(&["a", "b"]);
    let progress = Progress::default();
    progress.stop();
    let plan = prepare(&targets, &guard(), &progress);
    assert_eq!(reasons(&plan), [Reason::Stopped; 2]);
}

/// O Windows tiraria o ponto do fim e chegaria a outro arquivo.
#[cfg(windows)]
#[test]
fn a_name_with_a_final_dot_reaches_the_right_file() {
    let ground = Ground::new(&["a"]);
    let folder = fs::canonicalize(ground.folder.path()).unwrap();
    fs::write(folder.join("a."), "com ponto").unwrap();
    let outcomes = ground.delete(&["a."]);
    assert!(outcomes[0].is_gone());
    assert_eq!(fs::read_to_string(ground.at("a")).unwrap(), "a");
    assert!(fs::symlink_metadata(folder.join("a.")).is_err());
}

#[test]
fn protected_items_are_known_before_checking() {
    let ground = Ground::new(&["a/b/1", "c"]);
    let guard = Guard::new(&[ground.at("a/b")]).unwrap();
    let refusals = guard.refusals(&ground.targets(&["a", "a/b", "a/b/1", "c"]));
    let found: Vec<_> = refusals
        .into_iter()
        .map(|refusal| (refusal.item, refusal.contents_may_leave))
        .collect();
    let expected = [("a", true), ("a/b", false), ("a/b/1", false)];
    assert_eq!(found, expected.map(|(item, open)| (address(item), open)));
}
