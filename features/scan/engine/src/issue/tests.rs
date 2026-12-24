use super::{IssueKind, Issues, MAX_DETAILS, Operation};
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
