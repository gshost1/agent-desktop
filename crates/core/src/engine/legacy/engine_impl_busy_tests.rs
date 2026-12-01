use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, window},
    legacy_engine::LegacyEngine,
    legacy_home::LegacyHome,
};
use crate::wait::deadline::{VirtualClock, sleep};
use crate::{
    AdapterError, ChangesSince, Deadline, Engine, EngineAction, EngineLocator, ErrorCode,
    PointerButton, Target, WINDOW_INVENTORY_TIMEOUT_KIND,
};
use serde_json::json;

fn busy() -> AdapterError {
    AdapterError::new(
        ErrorCode::AppUnresponsive,
        "Accessibility surface read was incomplete for AXWindows",
    )
    .with_details(json!({ "retryable": true, "ax_error": -25204 }))
}

fn cg_stall() -> AdapterError {
    AdapterError::timeout("CoreGraphics window inventory stalled").with_details(json!({
        "kind": WINDOW_INVENTORY_TIMEOUT_KIND,
        "source": "core_graphics_worker",
        "last_good_age_ms": 500,
        "retryable": true,
    }))
}

fn make_busy(adapter: &FakeAdapter) {
    adapter.seams.lock().unwrap().effects.reads.snapshot_errors = vec![busy(); 64].into();
}

#[test]
fn a_busy_observe_since_an_unknown_version_is_gone_not_a_backwards_range() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(600).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let first = engine.model(&app, None, &deadline).unwrap();
    make_busy(&engine.adapter);
    let cut = engine
        .observe(&app, None, Some(first.version + 50), &deadline)
        .unwrap();
    assert_eq!(cut.changes, Some(ChangesSince::Gone));
}

#[test]
fn an_action_whose_after_read_falls_back_never_claims_no_change() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(600).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine.model(&app, None, &deadline).unwrap();
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(make_busy);
    let outcome = engine
        .act(
            &app,
            &Target::Locate {
                locator: EngineLocator::Match {
                    name: Some("Run".into()),
                    role: None,
                    text: None,
                    within: None,
                    nth: None,
                    after: None,
                },
            },
            &EngineAction::Click {
                count: 1,
                button: PointerButton::Left,
            },
            &deadline,
        )
        .unwrap();
    assert!(outcome.changes.overflow, "{:?}", outcome.changes);
}

#[test]
fn a_busy_read_still_binds_a_window_that_just_appeared() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(600).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine.model(&app, None, &deadline).unwrap();
    engine
        .adapter
        .windows
        .lock()
        .unwrap()
        .push(window("w-3", "Late", false));
    make_busy(&engine.adapter);
    let cut = engine.model(&app, None, &deadline).unwrap();
    let late = cut
        .windows
        .iter()
        .find(|window| window.title == "Late")
        .expect("the fallback lists the new window");
    let bound = engine
        .with_state(&app, Deadline::standard().unwrap(), |_, state, _| {
            Ok(state.window_id(late.id).map(str::to_owned))
        })
        .unwrap();
    assert_eq!(bound.as_deref(), Some("w-3"));
}

#[test]
fn a_cg_stall_never_reports_a_previously_known_window_closed() {
    let _home = LegacyHome::new();
    let clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(400).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let before = engine.model(&app, None, &deadline).unwrap();
    engine.adapter.windows.lock().unwrap().clear();
    {
        let mut seams = engine.adapter.seams.lock().unwrap();
        let reads = &mut seams.effects.reads;
        reads.cached_windows = vec![
            window("w-1", "Main", true),
            window("w-3", "Unknown to the engine", false),
        ];
        reads.inventory_errors.push_back((cg_stall(), true));
    }

    let observation = engine
        .observe(&app, None, Some(before.version), &deadline)
        .unwrap();
    assert_eq!(clock.elapsed().as_millis(), 375);
    assert_eq!(observation.model.windows, before.windows);
    assert_eq!(
        observation.model.truncated.unwrap().reason,
        "core_graphics_window_inventory_stalled"
    );
    let Some(ChangesSince::Changes(changes)) = observation.changes else {
        panic!("known version should yield changes");
    };
    assert!(changes.overflow);
    assert!(changes.records.is_empty());
}

#[test]
fn a_cg_stall_after_menu_dispatch_binds_a_new_ax_window_within_the_deadline() {
    let _home = LegacyHome::new();
    let clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(400).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine.model(&app, None, &deadline).unwrap();
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|fake| {
        let mut seams = fake.seams.lock().unwrap();
        let reads = &mut seams.effects.reads;
        reads.inventory_errors = vec![(cg_stall(), true); 2].into();
        reads.accessibility_windows = vec![window("w-3", "New document", false)];
        reads.accessibility_read_time = std::time::Duration::from_millis(20);
    });
    let outcome = engine
        .act(
            &app,
            &Target::Locate {
                locator: EngineLocator::MenuPath {
                    segments: vec!["File".into(), "New".into()],
                },
            },
            &EngineAction::Click {
                count: 1,
                button: PointerButton::Left,
            },
            &deadline,
        )
        .unwrap();

    assert!(matches!(
        outcome.delivery,
        crate::Delivery::Verified { .. } | crate::Delivery::Delivered
    ));
    assert_eq!(outcome.settle, crate::Settle::Capped { ms: 300 });
    assert!(outcome.changes.overflow);
    assert!(
        outcome
            .changes
            .records
            .iter()
            .any(|change| matches!(change, crate::Change::Truncated { .. }))
    );
    let id = outcome
        .changes
        .records
        .iter()
        .find_map(|change| match change {
            crate::Change::WindowOpened { window } if window.title == "New document" => {
                Some(window.id)
            }
            _ => None,
        })
        .expect("AX discovers the new document window");
    assert!(
        !outcome
            .changes
            .records
            .iter()
            .any(|change| matches!(change, crate::Change::WindowClosed { .. }))
    );
    assert_eq!(clock.elapsed().as_millis(), 370);
    assert_eq!(engine.adapter.seams.lock().unwrap().menus.len(), 1);
    let binding = engine
        .with_state(&app, deadline, |_, state, _| {
            Ok(state.window_id(id).map(str::to_owned))
        })
        .unwrap();
    assert_eq!(binding.as_deref(), Some("w-3"));

    sleep(deadline.remaining());
    let changes = engine
        .changes_since(&app, outcome.changes.from, &Deadline::standard().unwrap())
        .unwrap();
    assert!(matches!(changes, ChangesSince::Changes(changes) if changes.overflow));
}
