use crate::{
    Method, Progress, Reason, run,
    testing::{Ground, address, delete_now, guard, link_dir},
};
use proptest::{collection::vec, prelude::*, sample::Index};
use std::{collections::BTreeSet, fs};

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|&item| item.to_owned()).collect()
}

#[test]
fn only_what_was_asked_leaves() {
    let ground = Ground::new(&["a/1", "a/b/2", "a/vazia/", "ab", "c/1", "c/2"]);
    let outcomes = ground.delete(&["a", "c/1"]);
    assert!(outcomes.iter().all(|o| o.is_gone() && o.reason.is_none()));
    assert_eq!(outcomes[0].gone, [address("a")]);
    assert_eq!(ground.list(), set(&["ab", "c", "c/2"]));
}

#[test]
fn links_leave_without_their_target() {
    let ground = Ground::new(&["a/1", "alvo/2", "alvo/b/3"]);
    link_dir(&ground.at("alvo"), &ground.at("a/link"));
    link_dir(&ground.at("alvo"), &ground.at("solto"));
    let outcomes = ground.delete(&["a", "solto"]);
    assert!(outcomes.iter().all(|outcome| outcome.is_gone()));
    let left = ["alvo", "alvo/2", "alvo/b", "alvo/b/3"];
    assert_eq!(ground.list(), set(&left));
}

#[test]
fn what_came_after_the_confirmation_stays() {
    let ground = Ground::new(&["a/1", "a/b/2", "a/c/3", "a/c/4"]);
    let plan = ground.plan(&["a"]);
    ground.write("a/b/novo", "novo");
    ground.write("a/c/3", "mudou de tamanho");

    let outcome = delete_now(plan).remove(0);
    assert!(!outcome.is_gone());
    assert_eq!((outcome.reason, outcome.kept), (Some(Reason::Changed), 2));
    let gone: BTreeSet<_> = outcome.gone.into_iter().collect();
    let expected = ["a/1", "a/b/2", "a/c/4"].map(address);
    assert_eq!(gone, expected.into_iter().collect());
    let left = ["a", "a/b", "a/b/novo", "a/c", "a/c/3"];
    assert_eq!(ground.list(), set(&left));
}

#[test]
fn a_folder_that_became_a_link_is_not_followed() {
    let ground = Ground::new(&["a/b/1", "fora/1"]);
    let plan = ground.plan(&["a"]);
    fs::remove_dir_all(ground.at("a/b")).unwrap();
    link_dir(&ground.at("fora"), &ground.at("a/b"));
    let outcomes = delete_now(plan);
    assert_eq!(outcomes[0].reason, Some(Reason::Changed));
    assert!(ground.at("fora/1").exists());
}

#[test]
fn an_item_inside_another_is_already_gone() {
    let ground = Ground::new(&["a/1", "b"]);
    let outcomes = ground.delete(&["a", "a/1"]);
    assert!(outcomes[1].is_gone());
    assert_eq!(outcomes[1].reason, Some(Reason::Missing));
}

#[test]
fn stopping_keeps_what_did_not_leave() {
    let ground = Ground::new(&["a/1", "b"]);
    let plan = ground.plan(&["a", "b"]);
    let before = ground.list();
    let progress = Progress::default();
    progress.stop();
    let outcomes = run(plan, Method::Delete, &guard(), &progress);
    assert!(outcomes.iter().all(|o| o.reason == Some(Reason::Stopped)));
    assert_eq!(ground.list(), before);
}

#[test]
fn stopping_inside_a_folder_keeps_the_rest_of_it() {
    let ground = Ground::new(&["a/1", "a/b/2"]);
    let plan = ground.plan(&["a"]);
    let before = ground.list();
    let progress = Progress::default();
    progress.stop();
    let outcome = super::delete(&plan.items()[0], &guard(), &progress);
    assert_eq!(outcome.reason, Some(Reason::Stopped));
    assert_eq!(outcome.gone, []);
    assert_eq!(ground.list(), before);
}

#[test]
fn a_very_deep_folder_leaves_whole() {
    let ground = Ground::new(&[]);
    let mut folder = fs::canonicalize(ground.folder.path()).unwrap();
    let names = vec!["uma pasta com nome comprido"; 60];
    for name in &names {
        folder.push(name);
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("x"), "x").unwrap();
    }
    let outcomes = ground.delete(&[names[0]]);
    assert_eq!(outcomes[0].reason, None);
    assert_eq!(ground.list(), set(&[]));
}

#[test]
fn read_only_files_leave_too() {
    let ground = Ground::new(&["a/1", "2"]);
    for file in ["a/1", "2"] {
        let mut permissions = fs::metadata(ground.at(file)).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(ground.at(file), permissions).unwrap();
    }
    let outcomes = ground.delete(&["a", "2"]);
    assert!(outcomes.iter().all(|outcome| outcome.is_gone()));
}

#[cfg(windows)]
#[test]
fn an_open_file_stays_and_the_rest_leaves() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let ground = Ground::new(&["a/aberto", "a/outro"]);
    let _open = fs::File::options()
        .read(true)
        .share_mode(1)
        .open(ground.at("a/aberto"))
        .unwrap();
    let outcome = ground.delete(&["a"]).remove(0);
    assert_eq!((outcome.reason, outcome.kept), (Some(Reason::InUse), 1));
    assert_eq!(ground.list(), set(&["a", "a/aberto"]));
}

#[cfg(unix)]
#[test]
fn what_the_system_denies_stays() {
    use std::os::unix::fs::PermissionsExt as _;
    let ground = Ground::new(&["a/b/1", "a/2"]);
    let set_mode = |mode| {
        let permissions = fs::Permissions::from_mode(mode);
        fs::set_permissions(ground.at("a/b"), permissions).unwrap();
    };
    set_mode(0o555);
    let outcome = ground.delete(&["a"]).remove(0);
    set_mode(0o755);
    // O administrador passa por cima das permissões.
    if !rustix::process::geteuid().is_root() {
        assert_eq!(outcome.reason, Some(Reason::Denied));
        assert_eq!(ground.list(), set(&["a", "a/b", "a/b/1"]));
    }
}

/// Caminhos curtos, com repetição de nomes em pastas diferentes.
fn path() -> impl Strategy<Value = String> {
    vec("[abc]", 1..4).prop_map(|names| names.join("/") + "/f")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(60))]

    /// Depois da limpeza, sobra exatamente o que não foi pedido, e a árvore sem
    /// os itens que saíram é igual a uma leitura nova.
    #[test]
    fn the_tree_matches_a_new_reading(
        files in vec(path(), 1..12),
        chosen in vec(any::<Index>(), 1..5),
        changed in vec(any::<Index>(), 0..3),
    ) {
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        let ground = Ground::new(&files);
        let all: Vec<_> = ground.list().into_iter().collect();
        let chosen: Vec<_> = chosen.iter().map(|at| at.get(&all).as_str()).collect();
        let before = ground.scan();
        let plan = ground.plan(&chosen);
        let changed: BTreeSet<_> = changed.iter().map(|at| *at.get(&files)).collect();
        for file in &changed {
            ground.write(file, "conteúdo novo, bem maior que o anterior");
        }

        let outcomes = delete_now(plan);
        let is_chosen = |path: &String| {
            chosen.iter().any(|&item| {
                path.strip_prefix(item).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            })
        };
        let holds_changed = |path: &String| changed.iter().any(|file| file.starts_with(path.as_str()));
        let left: BTreeSet<_> = all.iter().filter(|path| !is_chosen(path) || holds_changed(path)).collect();
        let now = ground.list();
        prop_assert_eq!(now.iter().collect::<BTreeSet<_>>(), left);

        let gone: Vec<_> = outcomes.into_iter().flat_map(|outcome| outcome.gone).collect();
        let (tree, new) = (before.without(&gone).unwrap(), ground.scan());
        prop_assert_eq!(tree.root().file_count(), new.root().file_count());
        prop_assert_eq!(tree.root().dir_count(), new.root().dir_count());
        if changed.is_empty() {
            prop_assert_eq!(tree.root().disk(), new.root().disk());
        }
    }
}
