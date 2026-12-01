use super::LegacyEngine;
use crate::actions::capability::SET_FOCUS;
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, button},
    legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{
    Action, AdapterError, Deadline, Delivery, Engine, EngineAction, EngineError, EngineLocator,
    InteractionPolicy, PointerButton, RefusalCode, Target,
};
use serde_json::json;

fn adapter() -> FakeAdapter {
    let adapter = FakeAdapter::new();
    let mut source = button("axtok1:source");
    source.identity.name = Some("Source".into());
    source.presentation.available_actions = vec![SET_FOCUS.into()];
    let mut drop_target = button("axtok1:drop");
    drop_target.identity.name = Some("Drop".into());
    drop_target.presentation.bounds.as_mut().unwrap().x = 40.0;
    let mut root = node("window", "Fixture");
    root.children = vec![source, drop_target];
    adapter.trees.lock().unwrap().insert("w-1".into(), root);
    adapter
}

fn named(name: &str) -> Target {
    Target::Locate {
        locator: EngineLocator::Match {
            name: Some(name.into()),
            role: None,
            text: None,
            within: None,
            after: None,
            nth: None,
        },
    }
}

fn click() -> EngineAction {
    EngineAction::Click {
        count: 1,
        button: PointerButton::Left,
    }
}

fn assert_pointer_refused(error: EngineError, verb: &str) {
    assert_eq!(error.code, RefusalCode::PolicyDenied);
    assert_eq!(error.message, format!("{verb} moves the real pointer"));
    assert_eq!(error.details, Some(json!({ "needs": "pointer" })));
    assert!(!serde_json::to_string(&error).unwrap().contains("--headed"));
}

fn assert_refused_without_dispatch(action: EngineAction, verb: &str) {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(adapter());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let error = engine
        .act(&app, &named("Source"), &action, &deadline)
        .unwrap_err();
    assert_pointer_refused(error, verb);
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
}

#[test]
fn hover_defaults_to_pointer_denied_without_dispatch() {
    assert_refused_without_dispatch(EngineAction::Hover, "hover");
}

#[test]
fn drag_defaults_to_pointer_denied_without_dispatch() {
    assert_refused_without_dispatch(EngineAction::Drag { to: named("Drop") }, "drag");
}

#[test]
fn pointer_only_click_defaults_to_pointer_denied_without_dispatch() {
    assert_refused_without_dispatch(click(), "click");
}

#[test]
fn pointer_off_normalizes_a_click_fallback_refusal_from_the_adapter() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(adapter()).with_pointer_input(false);
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    *engine.adapter.next_action.lock().unwrap() = Some(Err(AdapterError::pointer_policy_denied(
        "Physical click fallback is disabled by the current interaction policy",
        InteractionPolicy::headless(),
    )));

    let error = engine
        .act(&app, &named("Drop"), &click(), &deadline)
        .unwrap_err();

    assert_pointer_refused(error, "click");
    let actions = engine.adapter.actions.lock().unwrap();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].policy, InteractionPolicy::headless());
}

#[test]
fn an_unrelated_policy_denial_on_click_keeps_its_message() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(adapter());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let message = "Inherited interaction lease does not identify the canonical lock file";
    *engine.adapter.next_action.lock().unwrap() = Some(Err(AdapterError::policy_denied(message)));

    let error = engine
        .act(&app, &named("Drop"), &click(), &deadline)
        .unwrap_err();

    assert_eq!(error.code, RefusalCode::PolicyDenied);
    assert_eq!(error.message, message);
    assert!(
        error
            .details
            .as_ref()
            .and_then(|details| details.get("needs"))
            .is_none()
    );
}

#[test]
fn opting_in_dispatches_hover_drag_and_pointer_only_click_with_headed_policy() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(adapter()).with_pointer_input(true);
    let app = engine
        .apps(&Deadline::standard().unwrap())
        .unwrap()
        .remove(0);
    for action in [
        EngineAction::Hover,
        EngineAction::Drag { to: named("Drop") },
        click(),
    ] {
        let outcome = engine
            .act(
                &app,
                &named("Source"),
                &action,
                &Deadline::standard().unwrap(),
            )
            .unwrap();
        assert_eq!(outcome.delivery, Delivery::Delivered);
    }
    let actions = engine.adapter.actions.lock().unwrap();
    assert_eq!(actions.len(), 3);
    assert!(matches!(actions[0].action, Action::Hover));
    let Action::Drag(drag) = &actions[1].action else {
        panic!("expected drag");
    };
    assert_eq!((drag.from.x, drag.to.x), (11.0, 50.0));
    assert!(matches!(actions[2].action, Action::Click));
    assert!(
        actions
            .iter()
            .all(|request| request.policy == InteractionPolicy::headed())
    );
}
