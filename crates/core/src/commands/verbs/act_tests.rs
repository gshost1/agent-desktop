use crate::{
    ActionOutcome, Change, ChangeSet, ChangesSince, Deadline, Delivery, EngineAction, EngineCall,
    EngineError, MemorySessionState, NodeId, Readback, RecordedCall, RecordedResult, RefOwner,
    RefusalCode, RoleWord, ScrollTo, SessionState, Settle, Target,
};

use super::super::{
    scroll_direction::ScrollDirection, target_spec::TargetSpec, test_support::*, verb::Verb,
};

#[test]
fn an_unreadable_app_after_delivery_keeps_the_cursor_and_says_so() {
    let app = app(1, "Editor");
    let click = crate::EngineAction::Click {
        count: 1,
        button: crate::PointerButton::Left,
    };
    let engine = replay(vec![
        record(
            EngineCall::Model {
                app: app.clone(),
                window: None,
            },
            observation(&app, vec![control(12, "Save", RoleWord::Button)]).model,
        ),
        action(&app, Target::Id { id: NodeId(12) }, click, 8, None),
        RecordedCall {
            call: EngineCall::Observe {
                app: app.clone(),
                window: None,
                since: Some(7),
            },
            result: RecordedResult::Err {
                error: EngineError {
                    code: RefusalCode::AppUnresponsive,
                    message: "Editor did not answer".into(),
                    candidates: vec![],
                    details: None,
                },
            },
        },
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.seed_cursor(&app, 7);
    assert_eq!(
        state.number(&RefOwner {
            app: app.clone(),
            id: NodeId(12)
        }),
        crate::RefNumber(1)
    );
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Click {
        target: TargetSpec::Ref("e1".into()),
        double: false,
        right: false,
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap();
    let text = reply.text().unwrap();
    assert!(text.contains("page changed: view unavailable\n"), "{text}");
    assert!(!text.contains("no visible page change"), "{text}");
    assert_eq!(state.cursor(&app), Some(7));
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn scroll_until_prints_the_net_change_not_every_step() {
    let app = app(1, "Editor");
    let mut before_item = control(12, "Level", RoleWord::Textbox);
    let crate::Item::Control(before_control) = &mut before_item else {
        unreachable!()
    };
    before_control.value = Some("a".into());
    let mut before = observation(&app, vec![before_item]);
    before.model.version = 0;
    let scroll_action = EngineAction::Scroll {
        to: ScrollTo::Down { amount: 1 },
    };
    let outcome = |version: u64, old: &str, new: &str| {
        record(
            EngineCall::Act {
                app: app.clone(),
                target: Target::Id { id: NodeId(10) },
                action: scroll_action.clone(),
            },
            ActionOutcome {
                target: NodeId(10),
                delivery: Delivery::Delivered,
                settle: Settle::Quiet { ms: 1 },
                changes: ChangeSet {
                    from: version - 1,
                    to: version,
                    records: vec![Change::Value {
                        id: NodeId(12),
                        old: Some(old.into()),
                        new: Some(new.into()),
                    }],
                    churn: vec![],
                    overflow: false,
                },
                model: None,
                readback: Some(Readback::Scroll {
                    moved: true,
                    at_end: false,
                }),
            },
        )
    };
    let mut after_item = control(12, "Level", RoleWord::Textbox);
    let crate::Item::Control(after_control) = &mut after_item else {
        unreachable!()
    };
    after_control.value = Some("c".into());
    let mut after = observation(&app, vec![after_item]);
    after.model.version = 2;
    after.changes = Some(ChangesSince::Changes(ChangeSet {
        from: 0,
        to: 2,
        records: vec![Change::Value {
            id: NodeId(12),
            old: Some("a".into()),
            new: Some("c".into()),
        }],
        churn: vec![],
        overflow: false,
    }));
    let engine = replay(vec![
        windows(&app),
        record(
            EngineCall::Model {
                app: app.clone(),
                window: None,
            },
            before.model,
        ),
        outcome(1, "a", "b"),
        search(&app, "Stop", vec![hit(Some(44), false)]),
        outcome(2, "b", "c"),
        search(&app, "Stop", vec![hit(Some(44), true)]),
        record(
            EngineCall::Observe {
                app: app.clone(),
                window: None,
                since: Some(0),
            },
            after,
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.seed_cursor(&app, 0);
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Scroll {
        direction: ScrollDirection::Down,
        until: Some("Stop".into()),
        to_end: false,
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap();
    let text = reply.text().unwrap();
    assert!(text.contains("was \"a\""), "{text}");
    assert!(!text.contains("was \"b\""), "{text}");
    assert_eq!(text.matches("textbox Level").count(), 1, "{text}");
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn scroll_until_nets_fallback_records_when_observe_carries_no_changes() {
    let app = app(1, "Editor");
    let mut before_item = control(12, "Level", RoleWord::Textbox);
    let crate::Item::Control(before_control) = &mut before_item else {
        unreachable!()
    };
    before_control.value = Some("a".into());
    let mut before = observation(&app, vec![before_item]);
    before.model.version = 0;
    let scroll_action = EngineAction::Scroll {
        to: ScrollTo::Down { amount: 1 },
    };
    let outcome = |version: u64, old: &str, new: &str| {
        record(
            EngineCall::Act {
                app: app.clone(),
                target: Target::Id { id: NodeId(10) },
                action: scroll_action.clone(),
            },
            ActionOutcome {
                target: NodeId(10),
                delivery: Delivery::Delivered,
                settle: Settle::Quiet { ms: 1 },
                changes: ChangeSet {
                    from: version - 1,
                    to: version,
                    records: vec![Change::Value {
                        id: NodeId(12),
                        old: Some(old.into()),
                        new: Some(new.into()),
                    }],
                    churn: vec![],
                    overflow: false,
                },
                model: None,
                readback: Some(Readback::Scroll {
                    moved: true,
                    at_end: false,
                }),
            },
        )
    };
    let mut after_item = control(12, "Level", RoleWord::Textbox);
    let crate::Item::Control(after_control) = &mut after_item else {
        unreachable!()
    };
    after_control.value = Some("c".into());
    let mut after = observation(&app, vec![after_item]);
    after.model.version = 2;
    let engine = replay(vec![
        windows(&app),
        record(
            EngineCall::Model {
                app: app.clone(),
                window: None,
            },
            before.model,
        ),
        outcome(1, "a", "b"),
        search(&app, "Stop", vec![hit(Some(44), false)]),
        outcome(2, "b", "c"),
        search(&app, "Stop", vec![hit(Some(44), true)]),
        record(
            EngineCall::Observe {
                app: app.clone(),
                window: None,
                since: Some(0),
            },
            after,
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.seed_cursor(&app, 0);
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Scroll {
        direction: ScrollDirection::Down,
        until: Some("Stop".into()),
        to_end: false,
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap();
    let text = reply.text().unwrap();
    assert!(text.contains("was \"a\""), "{text}");
    assert!(!text.contains("was \"b\""), "{text}");
    assert_eq!(text.matches("textbox Level").count(), 1, "{text}");
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn a_cursor_before_the_pre_action_read_falls_back_to_the_full_view() {
    let app = app(1, "Editor");
    let click = crate::EngineAction::Click {
        count: 1,
        button: crate::PointerButton::Left,
    };
    let mut before = observation(&app, vec![control(12, "Save", RoleWord::Button)]);
    before.model.version = 8;
    let mut after = observation(&app, vec![]);
    after.model.version = 9;
    after.changes = Some(ChangesSince::Changes(ChangeSet {
        from: 7,
        to: 9,
        records: vec![Change::Replaced {
            id: NodeId(23),
            item: control(23, "Following", RoleWord::Button),
        }],
        churn: vec![],
        overflow: false,
    }));
    let mut outcome = match action(&app, Target::Id { id: NodeId(12) }, click.clone(), 9, None) {
        RecordedCall {
            result: RecordedResult::Ok { value },
            ..
        } => serde_json::from_value::<crate::ActionOutcome>(value).unwrap(),
        _ => unreachable!(),
    };
    outcome.changes = ChangeSet {
        from: 8,
        to: 9,
        records: vec![],
        churn: vec![],
        overflow: false,
    };
    let engine = replay(vec![
        record(
            EngineCall::Model {
                app: app.clone(),
                window: None,
            },
            before.model,
        ),
        record(
            EngineCall::Act {
                app: app.clone(),
                target: Target::Id { id: NodeId(12) },
                action: click,
            },
            outcome,
        ),
        record(
            EngineCall::Observe {
                app: app.clone(),
                window: None,
                since: Some(7),
            },
            after,
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.seed_cursor(&app, 7);
    state.number(&RefOwner {
        app,
        id: NodeId(12),
    });
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Click {
        target: TargetSpec::Ref("e1".into()),
        double: false,
        right: false,
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap();
    let text = reply.text().unwrap();
    assert!(text.contains("page changed: full view\n"), "{text}");
    assert!(text.contains("app \"Editor\" window"), "{text}");
    assert!(!text.contains("~ [e2 button Following]"), "{text}");
    assert_eq!(engine.remaining(), 0);
}
