use super::LegacyEngine;
use crate::actions::capability::SET_FOCUS;
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, button},
    legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{
    Action, Deadline, Delivery, Engine, EngineAction, EngineLocator, InteractionPolicy,
    PointerButton, RefusalCode, Target,
};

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

#[test]
fn pointer_input_defaults_to_denied_without_dispatch() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(adapter());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    for action in [
        EngineAction::Hover,
        EngineAction::Drag { to: named("Drop") },
        click(),
    ] {
        let error = engine
            .act(&app, &named("Source"), &action, &deadline)
            .unwrap_err();
        assert_eq!(error.code, RefusalCode::PolicyDenied);
    }
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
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
