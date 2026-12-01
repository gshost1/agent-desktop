use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, window},
    legacy_engine::LegacyEngine,
    legacy_home::LegacyHome,
};
use crate::wait::deadline::{VirtualClock, sleep};
use crate::{
    ActionResult, AdapterError, ChangesSince, Deadline, Engine, EngineAction, EngineLocator,
    ErrorCode, PointerButton, Target, WINDOW_INVENTORY_TIMEOUT_KIND,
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
    let ChangesSince::Changes(persisted) = engine
        .changes_since(&app, before.version, &deadline)
        .unwrap()
    else {
        panic!("known version should yield persisted changes");
    };
    assert!(persisted.overflow);
    assert_eq!(persisted.to, observation.model.version);
    assert!(persisted.to > before.version);
    assert!(
        persisted
            .records
            .iter()
            .all(|change| matches!(change, crate::Change::Truncated { .. }))
    );
}

#[test]
fn a_failed_final_read_after_a_recovered_cg_stall_preserves_the_quiet_model() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(1_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    *engine.adapter.next_action.lock().unwrap() = Some(Ok(ActionResult::delivered_unverified(
        "click",
    )
    .with_verified_delivery()));
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|fake| {
        let mut seams = fake.seams.lock().unwrap();
        let reads = &mut seams.effects.reads;
        reads.inventory_reads = 0;
        reads.inventory_errors.push_back((cg_stall(), false));
        seams.effects.on_read = Some(|fake| {
            let mut seams = fake.seams.lock().unwrap();
            let reads = &mut seams.effects.reads;
            if reads.inventory_reads == 3 && reads.inventory_errors.is_empty() {
                reads
                    .inventory_errors
                    .push_back((AdapterError::internal("failed final read"), false));
            }
        });
    });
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

    assert_eq!(outcome.settle, crate::Settle::Quiet { ms: 200 });
    assert!(outcome.changes.overflow);
    assert!(outcome.changes.records.is_empty());
    assert_eq!(
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .reads
            .inventory_reads,
        4
    );
}

#[test]
fn a_cg_stall_marks_search_and_read_results_truncated() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    {
        let mut seams = engine.adapter.seams.lock().unwrap();
        let reads = &mut seams.effects.reads;
        reads.inventory_errors = vec![(cg_stall(), false); 2].into();
        reads.ax.windows = vec![window("w-1", "Main", true)];
    }

    let found = engine.search(&app, "Ready", None, &deadline).unwrap();
    assert!(!found.hits.is_empty());
    assert_eq!(
        found.truncated.unwrap().reason,
        "core_graphics_window_inventory_stalled"
    );
    let out = engine.read(&app, None, &deadline).unwrap();
    assert!(out.text.contains("Ready"));
    assert_eq!(
        out.truncated.unwrap().reason,
        "core_graphics_window_inventory_stalled"
    );
}

#[test]
fn a_cg_stall_after_menu_dispatch_binds_a_new_ax_window_within_the_deadline() {
    assert_stalled_action(400, 300, 0, 338);
}

#[test]
fn a_stalled_settle_uses_only_the_final_read_reserve_even_with_a_long_deadline() {
    assert_stalled_action(30_000, 5_000, 4, 5_595);
}

fn assert_stalled_action(budget_ms: u64, settle_ms: u64, ax_failures: usize, elapsed_ms: u128) {
    let _home = LegacyHome::new();
    let clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(budget_ms).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine.model(&app, None, &deadline).unwrap();
    engine.adapter.trees.lock().unwrap().insert(
        "w-3".into(),
        crate::engine::legacy::fake_adapter::tree("New document body", "axtok1:new"),
    );
    engine.adapter.seams.lock().unwrap().effects.reads.ax.errors =
        vec![AdapterError::timeout("AX is busy while settling"); ax_failures].into();
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|fake| {
        let mut seams = fake.seams.lock().unwrap();
        let reads = &mut seams.effects.reads;
        reads.inventory_errors = vec![(cg_stall(), true); 10].into();
        reads.ax.windows = vec![
            window("w-1", "Already bound by CG", true),
            window("w-3", "New document", false),
        ];
        reads.ax.delay = std::time::Duration::from_millis(20);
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
    let expected = if budget_ms < 5_000 {
        crate::Settle::Deadline { ms: settle_ms }
    } else {
        crate::Settle::Capped { ms: settle_ms }
    };
    assert_eq!(outcome.settle, expected);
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
    let elapsed = clock.elapsed().as_millis();
    assert_eq!(engine.adapter.seams.lock().unwrap().menus.len(), 1);
    assert_eq!(
        engine
            .adapter
            .reads
            .lock()
            .unwrap()
            .iter()
            .filter(|id| id.as_str() == "w-3")
            .count(),
        1
    );
    engine
        .with_state(&app, deadline, |_, state, _| {
            assert_eq!(state.window_id(id), Some("w-3"));
            let model = state.history.latest().unwrap();
            assert_eq!(model.windows.len(), 3);
            assert!(
                !crate::engine::legacy::query::search(model, "New document body", None).is_empty()
            );
            assert_eq!(
                model
                    .windows
                    .iter()
                    .filter(|window| window.title == "Already bound by CG")
                    .count(),
                1
            );
            assert_eq!(
                state
                    .windows
                    .iter()
                    .filter(|window| window.window_id == "w-1")
                    .count(),
                1
            );
            Ok(())
        })
        .unwrap();
    assert_eq!(elapsed, elapsed_ms);

    sleep(deadline.remaining());
    let changes = engine
        .changes_since(&app, outcome.changes.from, &Deadline::standard().unwrap())
        .unwrap();
    assert!(matches!(changes, ChangesSince::Changes(changes) if changes.overflow));
}
