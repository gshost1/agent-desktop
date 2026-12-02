use super::LegacyEngine;
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::fake_adapter::{FakeAdapter, button, tree, window};
use crate::engine::legacy::legacy_home::LegacyHome;
use crate::wait::deadline::{VirtualClock, now};
use crate::{
    Action, ActionResult, AppId, Change, ChangesSince, Deadline, Delivery, Direction, Engine,
    EngineAction, EngineLocator, Item, NodeId, PointerButton, RefusalCode, ScrollTo, Settle,
    Target, WindowKind,
};

fn fixture() -> (LegacyEngine<FakeAdapter>, AppId, Deadline) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(8_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    (engine, app, deadline)
}

fn click() -> EngineAction {
    EngineAction::Click {
        count: 1,
        button: PointerButton::Left,
    }
}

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
fn newly_opened_sheet_and_unfocused_window_are_returned_with_full_bodies() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine
        .adapter
        .windows
        .lock()
        .unwrap()
        .retain(|window| window.id == "w-1");
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|fake| {
        {
            let mut windows = fake.windows.lock().unwrap();
            windows[0].state.is_focused = false;
            windows.push(window("w-2", "New sheet", true));
            windows.push(window("w-3", "New window", false));
        }
        {
            let mut trees = fake.trees.lock().unwrap();
            trees.insert("w-2".into(), tree("Sheet body", "axtok1:sheet"));
            trees.insert("w-3".into(), tree("Loading", "axtok1:window"));
        }
        fake.seams.lock().unwrap().effects.on_read = Some(|fake| {
            let reads = fake.reads.lock().unwrap();
            if reads.last().is_some_and(|window| window == "w-3")
                && reads.iter().filter(|window| *window == "w-3").count() == 3
            {
                fake.trees
                    .lock()
                    .unwrap()
                    .insert("w-3".into(), tree("Window body", "axtok1:window"));
            }
        });
    });
    let target = Target::Locate {
        locator: named("Run"),
    };
    let outcome = engine.act(&app, &target, &click(), &deadline).unwrap();
    assert_eq!(outcome.settle, Settle::Quiet { ms: 700 });
    let opened: Vec<_> = outcome
        .changes
        .records
        .iter()
        .filter_map(|change| match change {
            Change::WindowOpened { window } => Some(window),
            _ => None,
        })
        .collect();
    assert_eq!(opened.len(), 2);
    for (kind, title, text) in [
        (WindowKind::Sheet, "New sheet", "Sheet body"),
        (WindowKind::Window, "New window", "Window body"),
    ] {
        let found = opened.iter().find(|window| window.title == title).unwrap();
        assert_eq!(found.kind, kind);
        let body = serde_json::to_string(&found.body).unwrap();
        assert!(body.contains(text));
    }
}

#[test]
fn action_polls_until_a_late_model_change_has_settled() {
    let _home = LegacyHome::new();
    let clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let engine = engine.with_quiet_ms(600);
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|fake| {
        fake.reads.lock().unwrap().clear();
        fake.seams.lock().unwrap().effects.on_read = Some(|fake| {
            if fake.reads.lock().unwrap().len() == 29 {
                fake.trees.lock().unwrap().get_mut("w-1").unwrap().children[0].children[0]
                    .identity
                    .name = Some("Late update".into());
            }
        });
    });
    let started = now();
    let result = engine
        .act(
            &app,
            &Target::Locate {
                locator: named("Run"),
            },
            &click(),
            &deadline,
        )
        .unwrap();
    assert_eq!(result.settle, Settle::Quiet { ms: 3400 });
    assert_eq!(
        clock.elapsed().as_millis(),
        now().duration_since(started).as_millis()
    );
    assert!(!result.changes.overflow);
    assert!(result.changes.records.iter().any(|change| matches!(
        change, Change::Text { new, .. } if new == "Late update"
    )));
}

#[test]
fn failed_post_action_reads_preserve_verified_and_unverified_delivery() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, _) = fixture();
    for verified in [true, false] {
        let deadline = Deadline::after(350).unwrap();
        let action_result = ActionResult::delivered_unverified("click");
        *engine.adapter.next_action.lock().unwrap() = Some(Ok(if verified {
            action_result.with_verified_delivery()
        } else {
            action_result
        }));
        engine.adapter.seams.lock().unwrap().effects.on_action = Some(|fake| {
            fake.seams.lock().unwrap().effects.fail_reads = true;
        });
        let target = Target::Locate {
            locator: named("Run"),
        };
        let result = engine.act(&app, &target, &click(), &deadline).unwrap();
        assert_eq!(
            result.delivery,
            if verified {
                Delivery::Verified {
                    signal: "click".into(),
                }
            } else {
                Delivery::Delivered
            }
        );
        assert_eq!(result.settle, Settle::Deadline { ms: 262 });
        assert!(result.changes.overflow);
        assert!(result.changes.records.is_empty());
        engine.adapter.seams.lock().unwrap().effects.fail_reads = false;
    }
}

#[test]
fn a_failed_final_poll_preserves_and_saves_the_last_good_model() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, _) = fixture();
    let deadline = Deadline::after(350).unwrap();
    let before = engine.model(&app, None, &deadline).unwrap();
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|fake| {
        fake.trees.lock().unwrap().get_mut("w-1").unwrap().children[0].children[0]
            .identity
            .name = Some("Completed before failure".into());
        fake.seams.lock().unwrap().effects.on_read = Some(|fake| {
            fake.seams.lock().unwrap().effects.fail_reads = true;
            fake.windows
                .lock()
                .unwrap()
                .retain(|window| window.id != "w-1");
        });
    });
    let target = Target::Locate {
        locator: named("Run"),
    };
    let result = engine.act(&app, &target, &click(), &deadline).unwrap();
    assert_eq!(result.settle, Settle::Deadline { ms: 262 });
    assert!(result.changes.overflow);
    assert_eq!(result.changes.from, before.version);
    assert!(result.changes.to > result.changes.from);
    assert!(
        matches!(result.changes.records.as_slice(), [Change::Text { new, .. }]
        if new == "Completed before failure")
    );
    let ChangesSince::Changes(saved) = engine
        .changes_since(&app, before.version, &Deadline::standard().unwrap())
        .unwrap()
    else {
        panic!("no saved change history")
    };
    assert_eq!(saved.records, result.changes.records);
    assert!(!saved.overflow);
    engine
        .with_state(&app, Deadline::standard().unwrap(), |_, state, _| {
            assert_eq!(state.window_id(before.windows[0].id), Some("w-1"));
            Ok(())
        })
        .unwrap();
}

#[test]
fn directional_block_scroll_uses_its_first_actionable_descendant() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let mut root = node("window", "Fixture");
    let mut block = node("list", "Messages");
    let mut first = button("axtok1:first");
    first.identity.name = Some("First".into());
    block.children = vec![node("statictext", "Label"), first, button("axtok1:later")];
    root.children = vec![button("axtok1:outside"), block];
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    let target = Target::Block {
        label: "Messages".into(),
    };
    let outcome = engine
        .act(
            &app,
            &target,
            &EngineAction::Scroll {
                to: ScrollTo::Down { amount: 3 },
            },
            &deadline,
        )
        .unwrap();
    assert_eq!(outcome.delivery, Delivery::Delivered);
    let model = engine.model(&app, None, &deadline).unwrap();
    assert!(
        model.windows[0]
            .body
            .items
            .iter()
            .any(|item| matches!(item, Item::Block(block) if block.id == outcome.target))
    );
    let actions = engine.adapter.actions.lock().unwrap();
    assert_eq!(actions.len(), 1);
    assert!(matches!(
        actions[0].action,
        Action::Scroll(Direction::Down, 3)
    ));
    assert_eq!(
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .last_token
            .as_deref(),
        Some("axtok1:first")
    );
}

#[test]
fn window_key_accepts_the_window_id_and_a_non_ref_text_node() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let windows = engine.windows(&app, &deadline).unwrap();
    let focused = windows[0].id;
    let window_id = windows[1].id;
    let pressed = |id, in_target| {
        engine
            .act(
                &app,
                &Target::Id { id },
                &EngineAction::Press {
                    key: "Tab".into(),
                    in_target,
                },
                &deadline,
            )
            .unwrap()
    };
    assert_eq!(pressed(window_id, false).target, focused);
    assert_eq!(pressed(window_id, true).target, window_id);
    let id = engine.search(&app, "Other", None, &deadline).unwrap().hits[0]
        .id
        .unwrap();
    assert_ne!(id, window_id);
    assert_eq!(pressed(id, false).target, focused);
    let refused = engine
        .act(
            &app,
            &Target::Id { id },
            &EngineAction::Press {
                key: "Tab".into(),
                in_target: true,
            },
            &deadline,
        )
        .unwrap_err();
    assert_eq!(refused.code, RefusalCode::ActionNotSupported);
    let seams = engine.adapter.seams.lock().unwrap();
    assert_eq!(seams.effects.system.keys.app_keys.len(), 2);
    assert_eq!(seams.effects.system.keys.window_keys.len(), 1);
    let (window, combo) = &seams.effects.system.keys.window_keys[0];
    assert_eq!((window.id.as_str(), combo.key.as_str()), ("w-2", "tab"));
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
}

#[test]
fn cross_window_drag_refuses_cached_drop_geometry_before_dispatch() {
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let engine = engine.with_pointer_input(true);
    let window_id = engine.windows(&app, &deadline).unwrap()[1].id;
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .get_mut("w-2")
        .unwrap()
        .children[0]
        .children[1]
        .identity
        .name = Some("Drop".into());
    engine.model(&app, Some(window_id), &deadline).unwrap();
    let model = engine.model(&app, None, &deadline).unwrap();
    let find = |name| {
        crate::engine::legacy::locate::candidates(&model, &Default::default(), &named(name))
            .unwrap()[0]
    };
    let (source, drop) = (find("Run"), find("Drop"));
    engine.adapter.windows.lock().unwrap()[1]
        .bounds
        .as_mut()
        .unwrap()
        .x = 70.0;
    let refused = engine
        .act(
            &app,
            &Target::Id { id: source },
            &EngineAction::Drag {
                to: Target::Id { id: drop },
            },
            &deadline,
        )
        .unwrap_err();
    assert_eq!(refused.code, RefusalCode::ActionNotSupported);
    assert_eq!(
        refused.message,
        "Cross-window drag requires a fresh drop target"
    );
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
}

#[test]
fn element_from_a_closed_window_is_stale_before_dispatch() {
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let id = engine.locate(&app, &named("Run"), &deadline).unwrap()[0];
    engine
        .adapter
        .windows
        .lock()
        .unwrap()
        .retain(|window| window.id != "w-1");
    let error = engine
        .act(&app, &Target::Id { id }, &click(), &deadline)
        .unwrap_err();
    assert_eq!(error.code, RefusalCode::StaleRef);
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
}

#[test]
fn unknown_window_id_is_stale_when_focusing() {
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let error = engine.focus(&app, NodeId(1), &deadline).unwrap_err();
    assert_eq!(error.code, RefusalCode::StaleRef);
}
