use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, window},
    legacy_engine::LegacyEngine,
    legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{
    AdapterError, ChangesSince, Deadline, Engine, EngineAction, EngineLocator, ErrorCode,
    PointerButton, Target,
};
use serde_json::json;

fn busy() -> AdapterError {
    AdapterError::new(
        ErrorCode::AppUnresponsive,
        "Accessibility surface read was incomplete for AXWindows",
    )
    .with_details(json!({ "retryable": true, "ax_error": -25204 }))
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
