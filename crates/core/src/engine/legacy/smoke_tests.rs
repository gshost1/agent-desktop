use super::LegacyEngine;
use crate::actions::capability::SCROLL;
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, button, tree},
    legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{
    AccessibilityNode, Action, Deadline, Delivery, Direction, Engine, EngineAction, EngineLocator,
    PointerButton, RefusalCode, ScrollTo, Target, WaitCondition,
};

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
    assert_eq!(engine.adapter.seams.lock().unwrap().window_scrolls, 2);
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
