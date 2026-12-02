use super::{RowsUnreadAdapter, root_key};
use crate::adapter::ObservationOps;
use crate::engine::legacy::fake_adapter::{FakeAdapter, window};
use crate::locator::live_locator::{ObservationRequest, ObservationRoot};
use crate::{Deadline, TreeOptions};

#[test]
fn only_the_primary_observation_leaves_rows_unread() {
    let fake = FakeAdapter::new();
    let adapter = RowsUnreadAdapter {
        inner: &fake,
        proven: std::sync::Mutex::new(std::collections::HashSet::new()),
    };
    let window = window("w-1", "Main", true);
    let deadline = Deadline::standard().unwrap();
    let request = ObservationRequest::snapshot(&TreeOptions::default(), deadline)
        .validate()
        .unwrap();

    for _ in 0..2 {
        adapter
            .observe_tree(ObservationRoot::Window(&window), &request)
            .unwrap();
    }

    let rows = &fake.seams.lock().unwrap().effects.renderer.rows_unread;
    assert_eq!(rows.as_slice(), [true, false]);
}

#[test]
fn a_failed_primary_observation_does_not_mark_rows_proven() {
    let fake = FakeAdapter::new();
    fake.seams.lock().unwrap().effects.fail_reads = true;
    let adapter = RowsUnreadAdapter {
        inner: &fake,
        proven: std::sync::Mutex::new(std::collections::HashSet::new()),
    };
    let window = window("w-1", "Main", true);
    let deadline = Deadline::standard().unwrap();
    let request = ObservationRequest::snapshot(&TreeOptions::default(), deadline)
        .validate()
        .unwrap();

    assert!(
        adapter
            .observe_tree(ObservationRoot::Window(&window), &request)
            .is_err()
    );
    assert!(root_key(&ObservationRoot::Window(&window)).starts_with("window:"));
    assert!(!adapter.proven.lock().unwrap().contains("window:w-1"));
}
