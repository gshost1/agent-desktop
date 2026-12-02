use super::LegacyEngine;
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::fake_adapter::{FakeAdapter, button, tree};
use crate::engine::legacy::legacy_home::LegacyHome;
use crate::wait::deadline::VirtualClock;
use crate::{Action, Deadline, Delivery, Engine, EngineAction, EngineLocator, RefusalCode, Target};

fn named(name: &str) -> EngineLocator {
    EngineLocator::Match {
        name: Some(name.into()),
        role: None,
        text: None,
        within: None,
        nth: None,
        after: None,
    }
}

#[test]
fn drag_refreshes_endpoint_geometry_before_dispatch() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new()).with_pointer_input(true);
    let deadline = Deadline::after(8_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let mut root = tree("Ready", "axtok1:run");
    let mut drop = button("axtok1:drop");
    drop.identity.name = Some("Drop".into());
    root.children[0].children.push(drop);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    let source = engine.locate(&app, &named("Run"), &deadline).unwrap()[0];
    let drop = engine.locate(&app, &named("Drop"), &deadline).unwrap()[0];
    {
        let mut trees = engine.adapter.trees.lock().unwrap();
        let group = &mut trees.get_mut("w-1").unwrap().children[0];
        group.children[1].presentation.bounds.as_mut().unwrap().x = 31.0;
        group.children[2].presentation.bounds.as_mut().unwrap().x = 61.0;
    }
    engine.adapter.reads.lock().unwrap().clear();

    let outcome = engine
        .act(
            &app,
            &Target::Id { id: source },
            &EngineAction::Drag {
                to: Target::Id { id: drop },
            },
            &deadline,
        )
        .unwrap();

    assert_eq!(outcome.delivery, Delivery::Delivered);
    assert_eq!(
        engine.adapter.seams.lock().unwrap().effects.reads_at_action,
        Some(1)
    );
    let actions = engine.adapter.actions.lock().unwrap();
    let Action::Drag(params) = &actions[0].action else {
        panic!("expected a drag action")
    };
    assert_eq!(params.from.x, 41.0);
    assert_eq!(params.to.x, 71.0);
}

#[test]
fn a_drag_source_beyond_a_truncation_cut_still_requires_fresh_geometry() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new()).with_pointer_input(true);
    let deadline = Deadline::after(8_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let mut root = tree("Ready", "axtok1:run");
    let mut drop = button("axtok1:drop");
    drop.identity.name = Some("Drop".into());
    root.children[0].children.push(drop);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    let source = engine.locate(&app, &named("Run"), &deadline).unwrap()[0];
    let drop = engine.locate(&app, &named("Drop"), &deadline).unwrap()[0];
    {
        let mut trees = engine.adapter.trees.lock().unwrap();
        let group = &mut trees.get_mut("w-1").unwrap().children[0];
        group.children.remove(1);
        group.children_count = Some(3);
        group.subtree_truncated = true;
    }

    let error = engine
        .act(
            &app,
            &Target::Id { id: source },
            &EngineAction::Drag {
                to: Target::Id { id: drop },
            },
            &deadline,
        )
        .unwrap_err();

    assert_eq!(error.code, crate::RefusalCode::StaleRef);
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
}

#[test]
fn a_drag_locate_destination_cut_before_a_possible_duplicate_never_delivers() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new()).with_pointer_input(true);
    let deadline = Deadline::after(8_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let mut root = tree("Ready", "axtok1:run");
    let mut drop = button("axtok1:drop");
    drop.identity.name = Some("Drop".into());
    root.children[0].children.push(drop);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    let source = engine.locate(&app, &named("Run"), &deadline).unwrap()[0];
    {
        let mut trees = engine.adapter.trees.lock().unwrap();
        let group = &mut trees.get_mut("w-1").unwrap().children[0];
        group.children_count = Some(4);
        group.subtree_truncated = true;
    }

    let error = engine
        .act(
            &app,
            &Target::Id { id: source },
            &EngineAction::Drag {
                to: Target::Locate {
                    locator: named("Drop"),
                },
            },
            &deadline,
        )
        .unwrap_err();

    assert_eq!(error.code, RefusalCode::DeadlineBeforeSend);
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
}

#[test]
fn a_drag_block_destination_cut_before_a_possible_duplicate_never_delivers() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new()).with_pointer_input(true);
    let deadline = Deadline::after(8_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let mut root = tree("Ready", "axtok1:run");
    let mut list = node("list", "Drop list");
    list.children.push(button("axtok1:drop"));
    root.children[0].children.push(list);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    let source = engine.locate(&app, &named("Run"), &deadline).unwrap()[0];
    {
        let mut trees = engine.adapter.trees.lock().unwrap();
        let group = &mut trees.get_mut("w-1").unwrap().children[0];
        group.children_count = Some(4);
        group.subtree_truncated = true;
    }

    let error = engine
        .act(
            &app,
            &Target::Id { id: source },
            &EngineAction::Drag {
                to: Target::Block {
                    label: "Drop list".into(),
                },
            },
            &deadline,
        )
        .unwrap_err();

    assert_eq!(error.code, RefusalCode::DeadlineBeforeSend);
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
}
