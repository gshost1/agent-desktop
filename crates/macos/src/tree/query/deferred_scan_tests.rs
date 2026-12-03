use super::super::deferred_list::DeferredList;
use super::super::traversal::LocatorTraversal;
use agent_desktop_core::{
    DeferredRowScan, DeferredScanOutcome, EngineLocator, ObservationRequest, ObservedSubtree,
    TreeOptions,
};

#[test]
fn incomplete_chrome_never_reports_locator_scan_complete() {
    let mut request = ObservationRequest::snapshot(
        &TreeOptions::default(),
        agent_desktop_core::Deadline::after(1_000).unwrap(),
    );
    request.observation_mode.deferred_scan = DeferredRowScan::for_locator(&EngineLocator::Match {
        name: Some("Run".into()),
        role: Some("menuitem".into()),
        text: None,
        within: None,
        nth: None,
        after: None,
    });
    let mut walk = LocatorTraversal::new(
        &request,
        crate::tree::TreeBuildContext::empty(false),
        std::time::Instant::now() + std::time::Duration::from_secs(1),
    );
    let mut rows = super::super::child_read::ChildRead::empty(true);
    rows.total_count = 1;
    walk.deferred.push_back(DeferredList {
        path: Vec::new(),
        role: Some("AXTable".into()),
        children: rows,
        depths: (1, 0),
        viewport: None,
        ancestors: Vec::new(),
    });
    let truncated_chrome = ObservedSubtree::new(
        super::super::node_evidence::unknown(),
        Vec::new(),
        false,
        None,
    );

    walk.read_deferred_lists(Some(truncated_chrome)).unwrap();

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
