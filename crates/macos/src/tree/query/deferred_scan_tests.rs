use super::super::traversal::LocatorTraversal;
use agent_desktop_core::{DeferredScanOutcome, ObservationRequest, TreeOptions};

#[test]
fn proven_scan_ambiguity_is_terminal_over_later_incomplete_work() {
    let request = ObservationRequest::snapshot(
        &TreeOptions::default(),
        agent_desktop_core::Deadline::after(1_000).unwrap(),
    );
    let mut walk = LocatorTraversal::new(
        &request,
        crate::tree::TreeBuildContext::empty(false),
        std::time::Instant::now() + std::time::Duration::from_secs(1),
    );

    walk.note_scan_outcome(true, true);
    walk.note_scan_outcome(false, false);

    assert_eq!(
        walk.arena.stats.reads.locator_scan,
        DeferredScanOutcome::AmbiguousEarlyExit
    );
}

fn scan_for_name(name: &str) -> agent_desktop_core::DeferredRowScan {
    agent_desktop_core::DeferredRowScan::for_locator(&agent_desktop_core::EngineLocator::Match {
        name: Some(name.into()),
        role: None,
        text: None,
        within: None,
        nth: None,
        after: None,
    })
    .map(|scan| (*scan).clone())
    .unwrap()
}

fn scan_node(
    name: Option<&str>,
    title: Option<&str>,
    description: Option<&str>,
) -> crate::tree::query::deferred_scan_read::ScanNode {
    crate::tree::query::deferred_scan_read::ScanNode {
        role: Some("AXButton".into()),
        subrole: None,
        evidence: agent_desktop_core::NameEvidence {
            native_title: title.map(str::to_owned),
            description: description.map(str::to_owned),
            ..agent_desktop_core::NameEvidence::default()
        },
        name: name.map(str::to_owned),
        value: None,
        children: Vec::new(),
        complete: true,
    }
}

#[test]
fn scan_matching_carries_independent_description_evidence() {
    let scan = scan_for_name("Save draft");
    let independent = scan_node(Some("Save"), Some("Save"), Some("Save draft"));
    let mut targets = Vec::new();
    let mut scopes = Vec::new();

    super::collect_matches(&independent, &scan, &[0], &mut targets, &mut scopes);

    assert_eq!(targets, vec![(vec![0], 1, true)]);
}

#[test]
fn a_description_that_supplied_the_name_stays_in_the_description_tier() {
    let scan = scan_for_name("Save draft");
    let fallback = scan_node(Some("Save draft"), None, Some("Save draft"));
    let mut targets = Vec::new();
    let mut scopes = Vec::new();

    super::collect_matches(&fallback, &scan, &[0], &mut targets, &mut scopes);

    assert_eq!(targets, vec![(vec![0], 1, true)]);
}
