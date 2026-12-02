use super::{deliver, prepare};
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, app as app_info},
    legacy_engine::LegacyEngine,
    legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{
    ActionOutcome, AdapterError, AppId, Deadline, Delivery, DeliverySemantics, Engine,
    EngineAction, EngineError, ErrorCode, NodeId, RefusalCode, Target,
};
use serde_json::json;

fn press(
    engine: &LegacyEngine<FakeAdapter>,
    app: &AppId,
    window: NodeId,
    in_target: bool,
    deadline: &Deadline,
) -> Result<ActionOutcome, EngineError> {
    engine.act(
        app,
        &Target::Id { id: window },
        &EngineAction::Press {
            key: "Tab".into(),
            in_target,
        },
        deadline,
    )
}

#[test]
fn explicit_window_presses_route_by_fresh_focus() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let windows = engine.windows(&app, &deadline).unwrap();
    for window in &windows {
        let outcome = press(&engine, &app, window.id, true, &deadline).unwrap();
        assert_eq!(outcome.target, window.id);
        assert!(matches!(outcome.delivery, Delivery::Verified { .. }));
    }

    let initial = engine.adapter.windows.lock().unwrap().clone();
    let mut shifted = initial.clone();
    shifted[0].state.is_focused = false;
    shifted[1].state.is_focused = true;
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .system
        .window_lists = [shifted].into();
    press(&engine, &app, windows[0].id, true, &deadline).unwrap();

    let seams = engine.adapter.seams.lock().unwrap();
    let system = &seams.effects.system;
    assert_eq!(system.keys.app_keys.len(), 1);
    assert!(
        system
            .keys
            .app_keys
            .iter()
            .all(|(process, combo)| { process.pid == app_info().pid && combo.key == "tab" })
    );
    assert_eq!(
        system
            .keys
            .window_keys
            .iter()
            .map(|(window, combo)| (window.id.as_str(), combo.key.as_str()))
            .collect::<Vec<_>>(),
        [("w-2", "tab"), ("w-1", "tab")],
    );
}

#[test]
fn app_only_press_ignores_the_cli_selected_windows_focus() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let windows = engine.windows(&app, &deadline).unwrap();
    let focused = windows[0].id;
    let selected = windows[1].id;
    {
        let mut current = engine.adapter.windows.lock().unwrap();
        let dispatch = current.clone();
        let mut before = dispatch.clone();
        before[0].state.is_focused = false;
        before[1].state.is_focused = true;
        current[0].state.is_focused = false;
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .system
            .window_lists = [before, dispatch].into();
    }

    let outcome = press(&engine, &app, selected, false, &deadline).unwrap();

    assert_eq!(outcome.target, focused);
    assert!(matches!(outcome.delivery, Delivery::Verified { .. }));
    let reads = engine.adapter.reads.lock().unwrap();
    assert_eq!(reads[0], "w-2");
    assert!(!reads[1..].is_empty());
    assert!(reads[1..].iter().all(|window| window == "w-1"));
    let seams = engine.adapter.seams.lock().unwrap();
    let system = &seams.effects.system;
    assert_eq!(system.keys.app_keys.len(), 1);
    assert_eq!(system.keys.app_keys[0].0.pid, app_info().pid);
    assert_eq!(system.keys.app_keys[0].1.key, "tab");
    assert!(system.keys.window_keys.is_empty());
}

#[test]
fn app_only_press_settles_on_the_selected_window_when_none_is_focused() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    engine.adapter.windows.lock().unwrap()[0].state.is_focused = false;
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let selected = engine.windows(&app, &deadline).unwrap()[1].id;

    let outcome = press(&engine, &app, selected, false, &deadline).unwrap();

    assert_eq!(outcome.target, selected);
    let reads = engine.adapter.reads.lock().unwrap();
    assert!(reads.len() >= 2);
    assert!(reads.iter().all(|window| window == "w-2"));
}

#[test]
fn window_type_sends_text_to_the_app_and_stays_unfocused_without_a_readback() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let window = engine.windows(&app, &deadline).unwrap()[0].id;

    let outcome = engine
        .act(
            &app,
            &Target::Id { id: window },
            &EngineAction::Type {
                text: "héllo".into(),
            },
            &deadline,
        )
        .unwrap();

    assert_eq!(outcome.target, window);
    assert!(matches!(outcome.delivery, Delivery::Verified { .. }));
    let seams = engine.adapter.seams.lock().unwrap();
    let texts = &seams.effects.system.keys.app_texts;
    assert_eq!(texts.len(), 1);
    assert_eq!(texts[0].0.pid, app_info().pid);
    assert_eq!(texts[0].1, "héllo");
}

#[test]
fn no_window_target_routes_directly_to_the_app() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    engine.adapter.windows.lock().unwrap().clear();
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let combo = crate::engine::legacy::action_for::key_combo(&engine.adapter, "tab").unwrap();
    let delivery = engine
        .with_state(&app, deadline, |live, _, _| {
            let lease = prepare(&engine.adapter, live, deadline)?;
            deliver(&engine.adapter, live, None, &combo, &lease)
        })
        .unwrap();
    assert!(matches!(delivery, Delivery::Verified { .. }));
    assert_eq!(
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .system
            .keys
            .app_keys
            .len(),
        1
    );
}

fn app_focus_refusal() -> AdapterError {
    AdapterError::new(
        ErrorCode::ActionFailed,
        "Application has no verified focused element for keyboard delivery",
    )
    .with_details(json!({ "physical_delivery_started": false }))
    .unsent()
}

fn window_focus_refusal() -> AdapterError {
    AdapterError::stale_ref_because(
        "The named window's exact focus could not be confirmed, so no key was sent",
    )
    .with_details(json!({
        "check": "window_active",
        "cause": "exact_window_focus_unconfirmed",
        "physical_delivery_started": false,
        "window_id": "w-2",
    }))
    .unsent()
}

fn assert_unsent_focus_refusal(focused: bool, refusal: AdapterError) {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let window = engine
        .windows(&app, &deadline)
        .unwrap()
        .into_iter()
        .find(|window| window.focused == focused)
        .unwrap();
    let details = refusal.details.clone();
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .system
        .keys
        .key_error = Some(refusal);
    let error = press(&engine, &app, window.id, !focused, &deadline).unwrap_err();
    assert_eq!(error.code, RefusalCode::ActionFailed);
    assert_eq!(
        error.message,
        format!(
            "could not confirm {} has keyboard focus, so no key was sent",
            app.name
        ),
    );
    let got = error.details.unwrap();
    let expected = details.unwrap();
    for (key, value) in expected.as_object().unwrap() {
        assert_eq!(&got[key], value);
    }
    assert_eq!(got["operation"], "press");
    assert!(got["node_id"].is_u64());
    let seams = engine.adapter.seams.lock().unwrap();
    assert!(seams.effects.system.keys.app_keys.is_empty());
    assert!(seams.effects.system.keys.window_keys.is_empty());
}

#[test]
fn macos_app_level_focus_refusal_is_mapped_before_delivery() {
    assert_unsent_focus_refusal(true, app_focus_refusal());
}

#[test]
fn macos_exact_window_focus_refusal_is_mapped_before_delivery() {
    assert_unsent_focus_refusal(false, window_focus_refusal());
}

#[test]
fn press_maps_unsent_timeouts_and_preserves_errors_after_sending() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let windows = engine.windows(&app, &deadline).unwrap();
    for (window, refusal) in windows
        .iter()
        .zip([app_focus_refusal(), window_focus_refusal()])
    {
        let press_with_error = |error| {
            engine
                .adapter
                .seams
                .lock()
                .unwrap()
                .effects
                .system
                .keys
                .key_error = Some(error);
            press(&engine, &app, window.id, true, &deadline)
        };
        let message = "App was busy";
        let error = press_with_error(AdapterError::timeout(message).unsent()).unwrap_err();
        assert_eq!(error.code, RefusalCode::DeadlineBeforeSend);
        assert_eq!(error.message, message);

        let message = refusal.message.clone();
        let after_sending =
            press_with_error(refusal.with_disposition(DeliverySemantics::DeliveredUnverified))
                .unwrap();
        assert!(matches!(
            after_sending.delivery, Delivery::Uncertain { message: actual, .. } if actual == message
        ));
    }
}
