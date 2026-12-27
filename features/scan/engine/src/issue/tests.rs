use super::{IssueKind, Issues, MAX_DETAILS, Operation};
use hectare_core::{Batch, Item, TreeBuilder};
use std::{io, path::PathBuf};

fn add(issues: &mut Issues, kind: io::ErrorKind) -> bool {
    issues.add(|| PathBuf::from("a"), Operation::ReadItem, &kind.into())
}

#[test]
fn separates_the_kinds() {
    let mut issues = Issues::default();
    assert!(add(&mut issues, io::ErrorKind::PermissionDenied));
    assert!(add(&mut issues, io::ErrorKind::TimedOut));
    assert!(!add(&mut issues, io::ErrorKind::NotFound));
    assert_eq!(
        (issues.denied(), issues.failed(), issues.vanished()),
        (1, 1, 1)
    );
    assert_eq!(issues.total(), 2);
    let kinds: Vec<_> = issues.details().iter().map(|issue| issue.kind).collect();
    assert_eq!(kinds, [IssueKind::Denied, IssueKind::Failed]);
}

#[test]
fn keeps_counting_after_the_details_are_full() {
    let mut issues = Issues::default();
    for _ in 0..MAX_DETAILS + 5 {
        add(&mut issues, io::ErrorKind::PermissionDenied);
    }
    assert_eq!(issues.details().len(), MAX_DETAILS);
    assert_eq!(issues.denied(), MAX_DETAILS as u64 + 5);
}

#[test]
fn a_saved_reading_lists_the_folders_that_were_cut() {
    let mut builder = TreeBuilder::new(b"raiz").unwrap();
    let ids = builder.dir_ids();
    let [open, closed, inside] = [(); 3].map(|()| ids.next().unwrap());
    let mut root = Batch::new(builder.root_dir());
    root.push(b"aberta", Item::dir(open)).unwrap();
    root.push(b"fechada", Item::dir(closed)).unwrap();
    builder.add(&root).unwrap();
    let mut batch = Batch::new(open);
    batch.push(b"dentro", Item::dir(inside)).unwrap();
    builder.add(&batch).unwrap();
    for folder in [closed, inside] {
        let mut batch = Batch::new(folder);
        batch.mark_incomplete();
        builder.add(&batch).unwrap();
    }
    let issues = Issues::of_saved(&builder.finish().unwrap());
    assert_eq!(
        (issues.total(), issues.denied(), issues.failed()),
        (2, 0, 0)
    );
    let paths: Vec<_> = issues.details().iter().map(|issue| &issue.path).collect();
    let root = PathBuf::from("raiz");
    assert_eq!(paths, [&root.join("aberta/dentro"), &root.join("fechada")]);
}
