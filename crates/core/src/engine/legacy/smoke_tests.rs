use super::LegacyEngine;
use crate::actions::capability::SCROLL;
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, app as app_info, button, tree},
    legacy_home::LegacyHome,
};
use crate::system::launch_result::LaunchResult;
use crate::wait::deadline::VirtualClock;
use crate::{
    AccessibilityNode, Action, AdapterError, Deadline, Delivery, Direction, Engine, EngineAction,
    EngineLocator, PointerButton, RefusalCode, ScrollTo, Target, WaitCondition,
};
use serde_json::json;

#[test]
fn cold_launch_uses_full_budget_and_waits_for_a_readable_window() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let adapter = FakeAdapter::new();
    let info = app_info();
    {
        let mut seams = adapter.seams.lock().unwrap();
        seams.effects.system.launch_result = Some(Ok(LaunchResult {
            app: info.name.clone(),
            pid: info.pid,
            process_instance: info.process_instance,
            window: None,
            renderer: None,
            cdp: None,
            notes: Default::default(),
        }));
        seams.effects.system.window_lists.push_back(Vec::new());
        seams
            .effects
            .reads
            .snapshot_errors
            .push_back(AdapterError::timeout("First window was not yet readable"));
    }
    let engine = LegacyEngine::new(adapter);
    let app = engine
        .launch(&info.name, &Deadline::after(5_000).unwrap())
        .unwrap();
    assert_eq!(app.pid, i32::try_from(info.pid).unwrap());
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-1", "w-1"]);
    let seams = engine.adapter.seams.lock().unwrap();
    assert_eq!(seams.effects.system.launch_budgets, [(10_000, 10_000)]);
}

#[test]
fn launch_recovers_a_started_process_after_window_inventory_times_out() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let adapter = FakeAdapter::new();
    adapter.seams.lock().unwrap().effects.system.launch_result = Some(Err(AdapterError::timeout(
        "Window inventory elapsed after launch",
    )
    .with_disposition(crate::DeliverySemantics::DeliveredUnverified)));
    let engine = LegacyEngine::new(adapter);
    let app = engine
        .launch(&app_info().name, &Deadline::after(12_000).unwrap())
        .unwrap();
    assert_eq!(
        app.started_ms,
        engine.adapter.started_ms.lock().unwrap().unwrap()
    );
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-1"]);
    let seams = engine.adapter.seams.lock().unwrap();
    assert_eq!(seams.effects.system.launch_budgets, [(12_000, 12_000)]);
}

#[test]
fn launch_returns_a_running_process_after_the_window_budget_expires() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let adapter = FakeAdapter::new();
    {
        let mut seams = adapter.seams.lock().unwrap();
        seams.effects.system.launch_result = Some(Err(AdapterError::timeout(
            "Window inventory used the launch budget",
        )
        .with_disposition(crate::DeliverySemantics::DeliveredUnverified)));
        seams.effects.system.launch_consumes_budget = true;
    }
    let engine = LegacyEngine::new(adapter);
    let deadline = Deadline::after(10_000).unwrap();
    let app = engine.launch(&app_info().name, &deadline).unwrap();
    assert_eq!(app.pid, i32::try_from(app_info().pid).unwrap());
    assert!(deadline.is_expired());
    assert!(engine.adapter.reads.lock().unwrap().is_empty());
}

#[test]
fn launch_still_fails_when_no_process_started() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let adapter = FakeAdapter::new();
    *adapter.started_ms.lock().unwrap() = None;
    adapter.seams.lock().unwrap().effects.system.launch_result =
        Some(Err(AdapterError::timeout("Launch elapsed")
            .with_disposition(
                crate::DeliverySemantics::DeliveredUnverified,
            )));
    let engine = LegacyEngine::new(adapter);
    let error = engine
        .launch(&app_info().name, &Deadline::standard().unwrap())
        .unwrap_err();
    assert_eq!(error.code, RefusalCode::Timeout);
    assert!(engine.adapter.reads.lock().unwrap().is_empty());
}

fn cold_tree_reads(adapter: &FakeAdapter) {
    let reads = adapter.reads.lock().unwrap().len();
    let snapshot = if reads == 1 {
        node("window", "Empty first window")
    } else {
        let mut root = tree("Ready", "axtok1:seven");
        root.children[0].children.last_mut().unwrap().identity.name = Some("7".into());
        root
    };
    adapter.trees.lock().unwrap().insert("w-1".into(), snapshot);
}

fn named_seven() -> EngineLocator {
    EngineLocator::Match {
        name: Some("7".into()),
        role: Some("button".into()),
        text: None,
        within: None,
        after: None,
        nth: None,
    }
}

#[test]
fn click_rereads_an_empty_model_before_refusing_a_locator() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    {
        let mut seams = engine.adapter.seams.lock().unwrap();
        seams.effects.on_read = Some(cold_tree_reads);
        seams.effects.on_action = Some(|adapter| {
            assert_eq!(*adapter.reads.lock().unwrap(), ["w-1", "w-1"]);
        });
    }
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let outcome = engine
        .act(
            &app,
            &Target::Locate {
                locator: named_seven(),
            },
            &EngineAction::Click {
                count: 1,
                button: PointerButton::Left,
            },
            &deadline,
        )
        .unwrap();
    assert_eq!(outcome.delivery, Delivery::Delivered);
    assert_eq!(engine.adapter.actions.lock().unwrap().len(), 1);
}

#[test]
fn locate_rereads_an_empty_model_before_refusing_a_locator() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    engine.adapter.seams.lock().unwrap().effects.on_read = Some(cold_tree_reads);
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let located = engine.locate(&app, &named_seven(), &deadline).unwrap();
    assert_eq!(located.len(), 1);
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-1", "w-1"]);
}

#[test]
fn untargeted_press_uses_the_app_and_maps_unsent_focus_refusal() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let id = engine.windows(&app, &deadline).unwrap()[0].id;
    let press = |key: &str| {
        engine.act(
            &app,
            &Target::Id { id },
            &EngineAction::Press {
                key: key.into(),
                in_target: false,
            },
            &deadline,
        )
    };
    assert!(matches!(
        press("2").unwrap().delivery,
        Delivery::Verified { .. }
    ));
    for refusal in [
        AdapterError::stale_ref_because("The named window lost focus").unsent(),
        AdapterError::timeout("The app's focus state could not be read"),
    ] {
        let details = json!({ "cause": "exact_window_focus_unconfirmed" });
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .system
            .app_key_error = Some(refusal.with_details(details.clone()));
        let error = press("escape").unwrap_err();
        assert_eq!(error.code, RefusalCode::ActionFailed);
        assert_eq!(
            error.message,
            format!(
                "could not confirm {} has keyboard focus, so no key was sent",
                app.name
            ),
        );
        assert_eq!(error.details, Some(details));
    }
    let seams = engine.adapter.seams.lock().unwrap();
    let keys = &seams.effects.system.app_keys;
    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0].0.pid, app_info().pid);
    assert_eq!(keys[0].1.key, "2");
    assert!(seams.effects.system.window_keys.is_empty());
}

fn list(name: &str, token: &str, width: f64) -> AccessibilityNode {
    let mut block = node("list", name);
    let mut child = button(token);
    child.presentation.bounds.as_mut().unwrap().width = width;
    block.children.push(child);
    block
}

#[test]
fn untargeted_scroll_prefers_the_largest_visible_area_then_a_scroll_ref() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let id = engine.windows(&app, &deadline).unwrap()[0].id;
    let scroll = |to| {
        engine.act(
            &app,
            &Target::Id { id },
            &EngineAction::Scroll { to },
            &Deadline::standard().unwrap(),
        )
    };
    let set_window = |children| {
        let mut root = node("window", "Fixture");
        root.children = children;
        engine
            .adapter
            .trees
            .lock()
            .unwrap()
            .insert("w-1".into(), root);
    };
    let token = || {
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .last_token
            .clone()
            .unwrap()
    };

    let mut hidden = list("Hidden", "axtok1:hidden", 300.0);
    hidden.children[0]
        .presentation
        .states
        .push(crate::tree::state::HIDDEN.into());
    let mut fallback = button("axtok1:scroll");
    fallback.presentation.available_actions.push(SCROLL.into());
    set_window(vec![
        list("Sidebar", "axtok1:side", 20.0),
        fallback.clone(),
        hidden,
        list("Files", "axtok1:files", 200.0),
    ]);
    assert_eq!(scroll(ScrollTo::Down { amount: 2 }).unwrap().target, id);
    assert_eq!(token(), "axtok1:files");

    set_window(vec![button("axtok1:plain"), fallback]);
    scroll(ScrollTo::Up { amount: 3 }).unwrap();
    assert_eq!(token(), "axtok1:scroll");

    set_window(vec![button("axtok1:plain")]);
    let error = scroll(ScrollTo::Down { amount: 1 }).unwrap_err();
    assert_eq!(error.code, RefusalCode::ActionNotSupported);
    let actions = engine.adapter.actions.lock().unwrap();
    assert_eq!(actions.len(), 2);
    assert!(matches!(
        actions[0].action,
        Action::Scroll(Direction::Down, 2)
    ));
    assert!(matches!(
        actions[1].action,
        Action::Scroll(Direction::Up, 3)
    ));
}

#[test]
fn text_wait_matches_a_control_description_case_insensitively() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let mut control = button("axtok1:primary");
    control.identity.name = Some("primary-button".into());
    control.identity.description = Some("Do the Primary Action now".into());
    let mut root = node("window", "Fixture");
    root.children.push(control);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    let deadline = Deadline::after(500).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let outcome = engine
        .wait(
            &app,
            &WaitCondition::Text {
                text: "pRiMaRy AcTiOn".into(),
            },
            &deadline,
        )
        .unwrap();
    assert!(outcome.met);
}
