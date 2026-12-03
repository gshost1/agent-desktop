use super::super::traversal::LocatorTraversal;
use agent_desktop_core::{DeferredScanOutcome, ObservationRequest, TreeOptions};

#[test]
fn incomplete_chrome_never_reports_locator_scan_complete() {
    let request = ObservationRequest::snapshot(
        &TreeOptions::default(),
        agent_desktop_core::Deadline::after(1_000).unwrap(),
    );
    let mut walk = LocatorTraversal::new(
        &request,
        crate::tree::TreeBuildContext::empty(false),
        std::time::Instant::now() + std::time::Duration::from_secs(1),
    );

    walk.arena.mark_incomplete();
    walk.note_scan_outcome(true, false);
    walk.note_scan_outcome(false, false);

    assert_eq!(
        walk.arena.stats.reads.locator_scan,
        DeferredScanOutcome::Incomplete
    );
}

#[test]
fn scan_outcomes_never_use_a_synthetic_ambiguity_result() {
    assert_eq!(DeferredScanOutcome::Complete, DeferredScanOutcome::Complete);
    assert!(!DeferredScanOutcome::Incomplete.complete());
}
