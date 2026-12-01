use super::*;
use crate::{ErrorCode, adapter::SnapshotSurface, refs::RefEntry};
use std::{sync::Mutex, time::Duration};

struct TimedResolver {
    observed: Mutex<Option<Duration>>,
}

impl ObservationOps for TimedResolver {
    fn resolve_element_strict(
        &self,
        _entry: &RefEntry,
        deadline: crate::Deadline,
    ) -> Result<NativeHandle, AdapterError> {
        *self.observed.lock().expect("capture lock") = Some(deadline.remaining());
        Ok(NativeHandle::null())
    }
}

#[test]
fn locator_anchor_never_falls_back_to_the_public_strict_resolver() {
    let resolver = TimedResolver {
        observed: Mutex::new(None),
    };

    let error = resolver
        .resolve_locator_anchor(&entry(), crate::Deadline::standard().unwrap())
        .err()
        .expect("unsupported exact-path resolution must fail closed");

    assert_eq!(error.code, ErrorCode::PlatformNotSupported);
    assert_eq!(*resolver.observed.lock().expect("capture lock"), None);
}

fn entry() -> RefEntry {
    RefEntry {
        process: crate::RefProcess {
            pid: crate::ProcessId::new(1),
            process_instance: Some("test-instance".into()),
        },
        identity: crate::RefEntryIdentity {
            retained_object: None,
            role: "button".into(),
            name: None,
            value: None,
            description: None,
            native_id: None,
            capture: crate::CaptureVerdict::Unique,
        },
        geometry: crate::RefGeometry {
            bounds_space: None,
            bounds: None,
            bounds_hash: None,
            screen_bounds_hash: None,
        },
        capabilities: crate::RefCapabilities {
            states: Vec::new(),
            available_actions: Vec::new(),
        },
        source: crate::RefSource {
            source_app: None,
            source_window_id: None,
            source_window_title: None,
            source_window_bounds_hash: None,
            source_surface: SnapshotSurface::Window,
            renderer_accessibility_forced: false,
        },
        scope: crate::RefScope {
            root_ref: None,
            path_is_absolute: false,
            path: Default::default(),
        },
    }
}

#[test]
fn preparing_a_window_inventory_is_a_no_op_by_default() {
    let resolver = TimedResolver {
        observed: Mutex::new(None),
    };
    assert!(resolver.prepare_window_inventory().is_ok());
    assert!(resolver.observed.lock().expect("capture lock").is_none());
}

#[test]
fn preparing_an_application_connection_is_a_no_op_by_default() {
    let resolver = TimedResolver {
        observed: Mutex::new(None),
    };
    assert!(
        resolver
            .prepare_application_connection(crate::ProcessId::new(7))
            .is_ok()
    );
    assert!(resolver.observed.lock().expect("capture lock").is_none());
}

#[test]
fn renderer_kind_and_process_start_are_not_supported_by_default() {
    let resolver = TimedResolver {
        observed: Mutex::new(None),
    };
    let deadline = crate::Deadline::after(1_000).expect("deadline");
    let renderer = resolver
        .renderer_kind(crate::ProcessId::new(7), deadline)
        .expect_err("no platform answer by default");
    assert!(renderer.is_default_not_supported("renderer_kind"));
    let started = resolver
        .process_started_ms(crate::ProcessId::new(7), deadline)
        .expect_err("no platform answer by default");
    assert!(started.is_default_not_supported("process_started_ms"));
}
