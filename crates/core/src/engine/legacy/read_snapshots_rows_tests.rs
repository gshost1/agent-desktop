use super::RowsUnreadAdapter;
use crate::adapter::ObservationOps;
use crate::engine::legacy::fake_adapter::{FakeAdapter, window};
use crate::locator::live_locator::{ObservationRequest, ObservationRoot};
use crate::{Deadline, TreeOptions};

#[test]
fn only_the_primary_observation_leaves_rows_unread() {
    let fake = FakeAdapter::new();
    let adapter = RowsUnreadAdapter { inner: &fake };
    let window = window("w-1", "Main", true);
    let deadline = Deadline::standard().unwrap();
    let primary = ObservationRequest::snapshot(&TreeOptions::default(), deadline)
        .validate()
        .unwrap();
    let mut proof = primary;
    proof.observation_mode.identity_proof = true;

    adapter
        .observe_tree(ObservationRoot::Window(&window), &primary)
        .unwrap();
    adapter
        .observe_tree(ObservationRoot::Window(&window), &proof)
        .unwrap();

    let rows = &fake.seams.lock().unwrap().effects.renderer.rows_unread;
    assert_eq!(rows.as_slice(), [true, false]);
}
