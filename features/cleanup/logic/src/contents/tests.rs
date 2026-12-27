use super::Contents;
use crate::{
    Progress,
    testing::{Ground, link_dir},
};

#[test]
fn an_ordinary_link_is_not_another_disk() {
    let ground = Ground::new(&["a/1", "fora/2"]);
    link_dir(&ground.at("fora"), &ground.at("a/link"));
    let contents = Contents::read(&ground.at("a"), &Progress::default()).unwrap();
    assert!(!contents.has_mount);
}
