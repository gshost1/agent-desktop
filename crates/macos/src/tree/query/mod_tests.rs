use super::*;
use agent_desktop_core::{
    NativeHandle, ObservationRoot, RefCapabilities, RefEntry, RefEntryIdentity, RefGeometry,
    RefProcess, RefScope, RefSource,
};

fn request_with_depth(max_depth: u8) -> ObservationRequest {
    ObservationRequest::snapshot(
        &agent_desktop_core::TreeOptions {
            max_depth,
            ..Default::default()
        },
        agent_desktop_core::Deadline::after(1_000).expect("deadline"),
    )
}

fn stats_reaching(max_logical_depth: u8) -> agent_desktop_core::LocatorStats {
    let mut stats = agent_desktop_core::LocatorStats::default();
    stats.traversal.max_logical_depth = max_logical_depth;
    stats
}

#[test]
fn a_walk_that_ended_before_the_cap_can_conclude_the_renderer_is_absent() {
    assert!(observation_reached_tree_end(
        &stats_reaching(4),
        &request_with_depth(10)
    ));
}

#[test]
fn a_walk_that_reached_the_cap_cannot_conclude_anything_about_the_renderer() {
    assert!(
        !observation_reached_tree_end(&stats_reaching(3), &request_with_depth(3)),
        "at the cap the tree may have ended there or been cut, and the observation \
             cannot tell which; demanding activation on that basis re-walked Chromium \
             trees until the deadline expired"
    );
    assert!(!observation_reached_tree_end(
        &stats_reaching(10),
        &request_with_depth(10)
    ));
}

#[test]
fn null_element_root_is_a_structured_stale_ref() {
    let pid = i32::try_from(std::process::id()).expect("test pid fits macOS pid_t");
    let process_instance = crate::system::process::process_identity::token_for_pid(pid)
        .expect("current process identity read")
        .expect("current process identity");
    let entry = RefEntry {
        process: RefProcess {
            pid: agent_desktop_core::ProcessId::try_from(pid).expect("test pid is positive"),
            process_instance: Some(process_instance),
        },
        identity: RefEntryIdentity {
            retained_object: None,
            role: "button".into(),
            name: Some("Save".into()),
            value: None,
            description: None,
            native_id: None,
            capture: agent_desktop_core::CaptureVerdict::Unknown,
        },
        geometry: RefGeometry {
            bounds_space: None,
            bounds: None,
            bounds_hash: None,
            screen_bounds_hash: None,
        },
        capabilities: RefCapabilities {
            states: Vec::new(),
            available_actions: Vec::new(),
        },
        source: RefSource {
            source_app: Some("Fixture".into()),
            source_window_id: None,
            source_window_title: None,
            source_window_bounds_hash: None,
            source_surface: Default::default(),
            renderer_accessibility_forced: false,
        },
        scope: RefScope {
            root_ref: None,
            path_is_absolute: false,
            path: Default::default(),
        },
    };
    let handle = NativeHandle::null();

    let error = resolve_root(
        ObservationRoot::Element {
            handle: &handle,
            entry: &entry,
            root_ref: Some("@e1"),
        },
        &ObservationRequest::snapshot(
            &agent_desktop_core::TreeOptions::default(),
            agent_desktop_core::Deadline::after(1_000).unwrap(),
        ),
        crate::tree::locator_deadline::from_timeout(
            std::time::Instant::now(),
            std::time::Duration::from_secs(1),
        ),
    )
    .err()
    .expect("null root must fail closed");

    assert_eq!(error.code, ErrorCode::StaleRef);
    assert_eq!(error.details.unwrap()["kind"], "locator_root_invalid");
}
