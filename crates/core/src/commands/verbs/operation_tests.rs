use crate::{
    Deadline, EngineAction, EngineCall, EngineError, EngineLocator, MemorySessionState, NodeId,
    Readback, RecordedCall, RecordedResult, RefOwner, RefusalCode, RoleWord, ScrollTo,
    SessionState, Target, WaitCondition, WaitOutcome,
};

use super::{
    scroll_direction::ScrollDirection, step::Step, target_spec::TargetSpec, test_support::*,
    verb::Verb, wait_spec::WaitSpec,
};

#[test]
fn check_uses_expand_for_disclosure_and_row_but_not_checkbox() {
    let app = app(1, "Editor");
    let pairs = [
        (
            RoleWord::Checkbox,
            "checkbox",
            EngineAction::SetChecked { checked: true },
        ),
        (
            RoleWord::Disclosure,
            "disclosure",
            EngineAction::Expand { expanded: true },
        ),
        (
            RoleWord::Row,
            "row",
            EngineAction::Expand { expanded: false },
        ),
    ];
    let mut calls = Vec::new();
    for (index, (control_role, role, kind)) in pairs.iter().enumerate() {
        let locator = EngineLocator::Match {
            name: Some("Option".into()),
            role: Some((*role).into()),
            text: None,
            within: None,
            nth: None,
            after: None,
        };
        calls.push(record(
            EngineCall::Locate {
                app: app.clone(),
                locator,
            },
            vec![NodeId(12)],
        ));
        calls.push(record(
            EngineCall::Model {
                app: app.clone(),
                window: Some(NodeId(12)),
            },
            observation(&app, vec![control(12, "Option", *control_role)]).model,
        ));
        calls.push(action(
            &app,
            Target::Id { id: NodeId(12) },
            kind.clone(),
            8 + index as u64,
            None,
        ));
    }
    let engine = replay(calls);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    for (role, _, _) in pairs {
        let target = TargetSpec::Name {
            name: "Option".into(),
            role: Some(role),
            qualifier: None,
        };
        let verb = if role == RoleWord::Row {
            Verb::Uncheck(target)
        } else {
            Verb::Check(target)
        };
        verb.execute(&mut ctx).unwrap();
    }
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn check_and_uncheck_refs_use_the_role_from_the_model() {
    for role in [RoleWord::Disclosure, RoleWord::Row, RoleWord::Checkbox] {
        let target = TargetSpec::Ref("e1".into());
        replay_model_check_pair(role, target);
    }
}

#[test]
fn check_and_uncheck_untyped_names_use_the_role_from_the_model() {
    for role in [RoleWord::Disclosure, RoleWord::Row, RoleWord::Checkbox] {
        let target = TargetSpec::Name {
            name: "Option".into(),
            role: None,
            qualifier: None,
        };
        replay_model_check_pair(role, target);
    }
}

fn replay_model_check_pair(role: RoleWord, target: TargetSpec) {
    let app = app(1, "Editor");
    let id = NodeId(12);
    let model = observation(&app, vec![control(id.0, "Option", role)]).model;
    let actions = match role {
        RoleWord::Checkbox => [
            EngineAction::SetChecked { checked: true },
            EngineAction::SetChecked { checked: false },
        ],
        _ => [
            EngineAction::Expand { expanded: true },
            EngineAction::Expand { expanded: false },
        ],
    };
    let mut calls = Vec::new();
    for (index, expected) in actions.into_iter().enumerate() {
        if let TargetSpec::Name { name, .. } = &target {
            calls.push(record(
                EngineCall::Locate {
                    app: app.clone(),
                    locator: EngineLocator::Match {
                        name: Some(name.clone()),
                        role: None,
                        text: None,
                        within: None,
                        nth: None,
                        after: None,
                    },
                },
                vec![id],
            ));
        }
        calls.push(record(
            EngineCall::Model {
                app: app.clone(),
                window: Some(id),
            },
            &model,
        ));
        calls.push(action(
            &app,
            Target::Id { id },
            expected,
            8 + index as u64,
            None,
        ));
    }
    let engine = replay(calls);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    if matches!(&target, TargetSpec::Ref(_)) {
        assert_eq!(state.number(&RefOwner { app, id }).to_string(), "e1");
    }
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    Verb::Check(target.clone()).execute(&mut ctx).unwrap();
    Verb::Uncheck(target).execute(&mut ctx).unwrap();
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn scroll_caps_until_and_to_end() {
    scroll_run(Some("Stop"), 20, |_, _| (true, false, false));
    scroll_run(None, 50, |_, _| (true, false, false));
}

#[test]
fn scroll_stops_when_visible_immobile_or_at_end() {
    scroll_run(Some("Stop"), 2, |step, _| (true, false, step == 2));
    scroll_run(Some("Stop"), 2, |step, _| (step != 2, false, false));
    scroll_run(None, 2, |step, _| (true, step == 2, false));
}

fn scroll_run(until: Option<&str>, count: u64, readback: impl Fn(u64, u64) -> (bool, bool, bool)) {
    let app = app(1, "Editor");
    let mut calls = vec![windows(&app)];
    calls.push(record(
        EngineCall::Model {
            app: app.clone(),
            window: None,
        },
        observation(&app, vec![]).model,
    ));
    for step in 1..=count {
        let (moved, at_end, visible) = readback(step, count);
        calls.push(action(
            &app,
            Target::Id { id: NodeId(10) },
            EngineAction::Scroll {
                to: ScrollTo::Down { amount: 1 },
            },
            step,
            Some(Readback::Scroll { moved, at_end }),
        ));
        if let Some(text) = until {
            calls.push(search(&app, text, vec![hit(Some(44), visible)]));
        }
    }
    let mut final_observation = observation(&app, vec![]);
    final_observation.model.version = count;
    calls.push(record(
        EngineCall::Observe {
            app: app.clone(),
            window: None,
            since: None,
        },
        final_observation,
    ));
    let engine = replay(calls);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    let deadline = Deadline::standard().unwrap();
    let verb = Verb::Scroll {
        direction: ScrollDirection::Down,
        until: until.map(str::to_owned),
        to_end: until.is_none(),
    };
    let reply = verb
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap();
    assert_eq!(
        reply.data()["outcomes"].as_array().unwrap().len() as u64,
        count
    );
    assert_eq!(state.cursor(&app), Some(count));
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn scroll_in_a_label_targets_that_block_without_reading_windows() {
    for (direction, to) in [
        (
            ScrollDirection::DownIn("Files".into()),
            ScrollTo::Down { amount: 1 },
        ),
        (
            ScrollDirection::UpIn("Files".into()),
            ScrollTo::Up { amount: 1 },
        ),
    ] {
        let app = app(1, "Editor");
        let engine = replay(vec![action(
            &app,
            Target::Block {
                label: "Files".into(),
            },
            EngineAction::Scroll { to },
            1,
            Some(Readback::Scroll {
                moved: true,
                at_end: false,
            }),
        )]);
        let mut state = MemorySessionState::new();
        state.set_current_app(&app);
        let deadline = Deadline::standard().unwrap();
        let reply = Verb::Scroll {
            direction,
            until: None,
            to_end: false,
        }
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap();
        assert!(reply.data()["outcome"].is_object());
        assert_eq!(engine.remaining(), 0);
    }
}

#[test]
fn an_ambiguous_block_label_numbers_no_blocks() {
    let app = app(1, "Editor");
    let engine = replay(vec![RecordedCall {
        call: EngineCall::Act {
            app: app.clone(),
            target: Target::Block {
                label: "Files".into(),
            },
            action: EngineAction::Scroll {
                to: ScrollTo::Down { amount: 1 },
            },
        },
        result: RecordedResult::Err {
            error: EngineError {
                code: RefusalCode::LocateAmbiguous,
                message: "2 blocks are labelled \"Files\"".into(),
                candidates: vec![NodeId(30), NodeId(31)],
                details: None,
            },
        },
    }]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    let deadline = Deadline::standard().unwrap();
    let error = Verb::Scroll {
        direction: ScrollDirection::DownIn("Files".into()),
        until: None,
        to_end: false,
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap_err();
    assert_eq!(error.code, "locate_ambiguous");
    assert!(!error.message.contains("candidates"));
    assert!(error.details.is_none());
    assert_eq!(
        error.hint.as_deref(),
        Some("scroll down <ref of a control inside it>")
    );
    assert_eq!(
        state.existing(&RefOwner {
            app: app.clone(),
            id: NodeId(30)
        }),
        None
    );
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn wait_timeout_preserves_wait_details() {
    let app = app(1, "Editor");
    let engine = replay(vec![record(
        EngineCall::Wait {
            app: app.clone(),
            condition: WaitCondition::Text {
                text: "Ready".into(),
            },
        },
        WaitOutcome {
            met: false,
            version: 9,
            elapsed_ms: 150,
            changes: crate::ChangeSet {
                from: 9,
                to: 9,
                records: Vec::new(),
                churn: Vec::new(),
                overflow: false,
            },
            model: None,
        },
    )]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    let deadline = Deadline::standard().unwrap();
    let error = Verb::Wait(WaitSpec::Text("Ready".into()))
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap_err();
    assert_eq!(error.code, "wait_timeout");
    assert_eq!(error.details.unwrap()["elapsed_ms"], 150);
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn do_keeps_five_notes_and_stops_on_a_failed_step() {
    let engine = replay(vec![]);
    let mut state = MemorySessionState::new();
    let deadline = Deadline::standard().unwrap();
    let notes = (1..=8)
        .map(|line| Step {
            line,
            app: None,
            verb: Verb::Note(match line {
                7 => Some("x".repeat(81)),
                8 => None,
                _ => Some(line.to_string()),
            }),
        })
        .collect();
    let reply = Verb::Do(notes)
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap();
    let envelope = reply.envelope("do");
    assert_eq!(envelope["error"]["code"], "note_too_long");
    assert_eq!(envelope["error"]["details"]["failed_step"], 7);
    let steps = envelope["error"]["details"]["steps_done"]
        .as_array()
        .unwrap();
    assert_eq!(steps.len(), 6);
    assert_eq!(steps[5]["receipt"], "ok note (5 of 5); dropped \"1\"");
    assert_eq!(state.notes(), ["2", "3", "4", "5", "6"]);
    Verb::Note(None)
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap();
    assert!(state.notes().is_empty());
    assert_eq!(engine.remaining(), 0);
}
