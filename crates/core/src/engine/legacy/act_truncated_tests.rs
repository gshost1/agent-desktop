use super::LegacyEngine;
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, button, tree},
    legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{
    AppId, Deadline, Delivery, Direction, Engine, EngineAction, EngineLocator, PointerButton,
    RefusalCode, ScrollTo, Target,
};

fn fixture() -> (LegacyEngine<FakeAdapter>, AppId, Deadline) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(15_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    (engine, app, deadline)
}

fn click_run() -> (Target, EngineAction) {
    (
        Target::Locate {
            locator: EngineLocator::Match {
                name: Some("Run".into()),
                role: None,
                text: None,
                within: None,
                nth: None,
                after: None,
            },
        },
        EngineAction::Click {
            count: 1,
            button: PointerButton::Left,
        },
    )
}

fn truncated_run_window() -> crate::AccessibilityNode {
    let mut root = tree("Ready", "axtok1:run");
    let group = &mut root.children[0];
    group.subtree_truncated = true;
    group.children_count = Some(4);
    root
}

#[test]
fn a_locator_match_cut_before_a_possible_duplicate_never_delivers() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), truncated_run_window());
    let (target, action) = click_run();

    let error = engine.act(&app, &target, &action, &deadline).unwrap_err();

    assert_eq!(error.code, RefusalCode::DeadlineBeforeSend);
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
}

#[test]
fn a_complete_read_with_one_locator_match_still_delivers() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let (target, action) = click_run();

    let outcome = engine.act(&app, &target, &action, &deadline).unwrap();

    assert_eq!(outcome.delivery, Delivery::Delivered);
    assert_eq!(engine.adapter.actions.lock().unwrap().len(), 1);
}

#[test]
fn a_block_match_cut_before_a_possible_duplicate_never_delivers() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let mut root = node("window", "Fixture");
    let mut block = node("list", "Messages");
    let mut first = button("axtok1:first");
    first.identity.name = Some("First".into());
    block.children = vec![first];
    block.children_count = Some(3);
    block.subtree_truncated = true;
    root.children = vec![block];
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);

    let error = engine
        .act(
            &app,
            &Target::Block {
                label: "Messages".into(),
            },
            &EngineAction::Scroll {
                to: ScrollTo::Down { amount: 3 },
            },
            &deadline,
        )
        .unwrap_err();

    assert_eq!(error.code, RefusalCode::DeadlineBeforeSend);
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
    assert!(
        !engine
            .adapter
            .actions
            .lock()
            .unwrap()
            .iter()
            .any(|request| matches!(request.action, crate::Action::Scroll(Direction::Down, 3)))
    );
}
