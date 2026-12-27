use super::{Depth, Job, Shared};
use crate::{Control, follow::Target};
use hectare_core::{TreeBuilder, TreeError};
use std::path::Path;

#[test]
fn a_limit_found_by_a_thread_becomes_the_result() {
    // O limite real, de 4 bilhões de itens, não cabe em um teste.
    let builder = TreeBuilder::new(b"/").unwrap();
    let (control, root) = (Control::new(), Path::new("/"));
    let (shared, queues) = Shared::new(
        Target::plain(root, &control),
        builder.dir_ids(),
        None,
        vec![Job::start(root, builder.root_dir(), None, Depth::All)],
        1,
    );
    shared.stop_at(TreeError::TooManyItems);
    assert!(shared.next(&queues[0]).is_none());
    assert_eq!(shared.into_result().unwrap_err(), TreeError::TooManyItems);
}
