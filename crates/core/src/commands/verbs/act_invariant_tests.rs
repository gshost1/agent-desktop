use crate::{
    ActionOutcome, Change, ChangeSet, ChangesSince, Deadline, Delivery, EngineCall, EngineError,
    MemorySessionState, NodeId, RecordedCall, RecordedResult, RefOwner, RefusalCode, RoleWord,
    SessionState, Settle, Target,
};

use super::super::{target_spec::TargetSpec, test_support::*, verb::Verb};

#[test]
fn act_uses_cached_session_model_not_overwritten_before() {
    let app = app(1, "Editor");
    let mut cached = observation(&app, vec![control(12, "Save", RoleWord::Button)]);
    cached.model.version = 7;
    cached.model.menubar = Some(crate::Block {
        id: NodeId(60),
        kind: crate::BlockKind::Menu,
        label: Some("File".into()),
        items: vec![],
        rows_below: None,
    });
    let mut live = observation(&app, vec![control(12, "Save", RoleWord::Button)]);
    live.model.version = 8;
    let outcome = ActionOutcome {
        target: NodeId(12),
        delivery: Delivery::Delivered,
        settle: Settle::Quiet { ms: 1 },
        changes: ChangeSet {
            from: 7,
            to: 9,
            records: vec![Change::MenuClosed { id: NodeId(60) }],
            churn: vec![],
            overflow: false,
        },
        model: None,
        readback: None,
    };
    let mut after = observation(&app, vec![control(12, "Save", RoleWord::Button)]);
    after.model.version = 9;
    after.changes = Some(ChangesSince::Changes(outcome.changes.clone()));
    let engine = replay(vec![
        record(
            EngineCall::Model {
                app: app.clone(),
                window: None,
            },
            live.model.clone(),
        ),
        record(
            EngineCall::Act {
                app: app.clone(),
                target: Target::Id { id: NodeId(12) },
                action: crate::EngineAction::Type { text: "x".into() },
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
    state.record_view(&cached.model);
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Type {
        target: None,
        text: "x".into(),
    }
    .execute(&mut context(&engine, &mut state, &deadline));
    let Ok(reply) = reply else {
        panic!("{}", reply.unwrap_err().text());
    };
    let text = reply.text().unwrap();
    assert!(text.contains("closed menu \"File\""), "{text}");
    assert_eq!(state.cursor(&app), Some(9));
    assert_eq!(state.model(&app, 9).map(|model| model.version), Some(9));
    assert_eq!(engine.remaining(), 0);
}

fn refusal_case(
    spec: TargetSpec,
    recorded_target: Target,
    role: RoleWord,
    name: &str,
    code: RefusalCode,
) -> (String, crate::ReplayEngine) {
    let app = app(1, "Editor");
    let before = observation(&app, vec![control(12, name, role)]);
    let click = crate::EngineAction::Click {
        count: 1,
        button: crate::PointerButton::Left,
    };
    let error = EngineError {
        code,
        message: "engine refusal without surface refs".into(),
        candidates: match &recorded_target {
            Target::Locate { .. } => vec![NodeId(12)],
            _ => vec![],
        },
        details: None,
    };
    let engine = replay(vec![
        record(
            EngineCall::Model {
                app: app.clone(),
                window: None,
            },
            before.model.clone(),
        ),
        RecordedCall {
            call: EngineCall::Act {
                app: app.clone(),
                target: recorded_target,
                action: click,
            },
            result: RecordedResult::Err { error },
        },
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    if matches!(spec, TargetSpec::Ref(_)) {
        state.number(&RefOwner {
            app: app.clone(),
            id: NodeId(12),
        });
    }
    let deadline = Deadline::standard().unwrap();
    let error = Verb::Click {
        target: spec,
        double: false,
        right: false,
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap_err();
    (error.text(), engine)
}

#[test]
fn engine_refusals_mint_surface_refs_never_pass_through() {
    let locate = Target::Locate {
        locator: crate::EngineLocator::Match {
            name: Some("Preview".into()),
            role: None,
            text: None,
            within: None,
            nth: None,
            after: None,
        },
    };
    for (spec, target) in [
        (TargetSpec::Ref("e1".into()), Target::Id { id: NodeId(12) }),
        (
            TargetSpec::Name {
                name: "Preview".into(),
                role: None,
                qualifier: None,
            },
            locate.clone(),
        ),
    ] {
        let (text, engine) = refusal_case(
            spec,
            target,
            RoleWord::Item,
            "Preview",
            RefusalCode::ActionNotSupported,
        );
        assert_eq!(
            text,
            "error action_not_supported: [e1 item Preview] takes no click\n"
        );
        assert_eq!(engine.remaining(), 0);
    }

    let locate = Target::Locate {
        locator: crate::EngineLocator::Match {
            name: Some("Bold".into()),
            role: None,
            text: None,
            within: None,
            nth: None,
            after: None,
        },
    };
    for (spec, target) in [
        (TargetSpec::Ref("e1".into()), Target::Id { id: NodeId(12) }),
        (
            TargetSpec::Name {
                name: "Bold".into(),
                role: None,
                qualifier: None,
            },
            locate,
        ),
    ] {
        let (text, engine) = refusal_case(
            spec,
            target,
            RoleWord::Button,
            "Bold",
            RefusalCode::ActionFailed,
        );
        assert_eq!(
            text,
            "error action_failed: Editor refused the click on [e1 button Bold]\n"
        );
        assert_eq!(engine.remaining(), 0);
    }
}

fn stale_view_case_setup(app: &crate::AppId) -> (MemorySessionState, crate::Observation) {
    let before = observation(app, vec![control(12, "Save", RoleWord::Button)]);
    let mut after = observation(app, vec![]);
    after.model.version = 9;
    let mut state = MemorySessionState::new();
    state.set_current_app(app);
    state.record_view(&before.model);
    state.number(&RefOwner {
        app: app.clone(),
        id: NodeId(12),
    });
    state.remember_ref_identity(crate::RefNumber(1), "[e1 button Save]".into());
    (state, after)
}

fn assert_stale_view(text: &str, state: &MemorySessionState, app: &crate::AppId, was: bool) {
    assert_eq!(text.contains("(was [e1 button Save])"), was, "{text}");
    assert!(text.contains("app \"Editor\" window \"Window\""), "{text}");
    assert_eq!(state.cursor(app), Some(9), "{text}");
    assert_eq!(state.model(app, 9).map(|model| model.version), Some(9));
}

#[test]
fn stale_ref_all_paths_attach_was_identity_and_view() {
    let app = app(1, "Editor");
    let click = crate::EngineAction::Click {
        count: 1,
        button: crate::PointerButton::Left,
    };
    let stale_error = || EngineError {
        code: RefusalCode::StaleRef,
        message: "target vanished".into(),
        candidates: vec![],
        details: None,
    };
    let observe_after = |app: &crate::AppId, since: Option<u64>, after: crate::Observation| {
        record(
            EngineCall::Observe {
                app: app.clone(),
                window: None,
                since,
            },
            after,
        )
    };

    let (mut state, after) = stale_view_case_setup(&app);
    let engine = replay(vec![
        RecordedCall {
            call: EngineCall::Act {
                app: app.clone(),
                target: Target::Id { id: NodeId(12) },
                action: click.clone(),
            },
            result: RecordedResult::Err {
                error: stale_error(),
            },
        },
        observe_after(&app, Some(7), after),
    ]);
    let deadline = Deadline::standard().unwrap();
    let error = Verb::Click {
        target: TargetSpec::Ref("e1".into()),
        double: false,
        right: false,
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap_err();
    assert_stale_view(&error.text(), &state, &app, true);
    assert_eq!(engine.remaining(), 0);

    let (mut state, after) = stale_view_case_setup(&app);
    let engine = replay(vec![
        record(
            EngineCall::Model {
                app: app.clone(),
                window: Some(NodeId(12)),
            },
            after.model.clone(),
        ),
        observe_after(&app, Some(7), after),
    ]);
    let error = Verb::Check(TargetSpec::Ref("e1".into()))
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap_err();
    assert_stale_view(&error.text(), &state, &app, true);
    assert_eq!(engine.remaining(), 0);

    let (mut state, after) = stale_view_case_setup(&app);
    let engine = replay(vec![
        record(
            EngineCall::Observe {
                app: app.clone(),
                window: Some(NodeId(12)),
                since: None,
            },
            after.clone(),
        ),
        observe_after(&app, Some(7), after),
    ]);
    let error = Verb::Snap(super::super::snap_options::SnapOptions {
        root: Some(TargetSpec::Ref("e1".into())),
        ..Default::default()
    })
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap_err();
    assert_stale_view(&error.text(), &state, &app, true);
    assert_eq!(engine.remaining(), 0);

    let (mut state, after) = stale_view_case_setup(&app);
    let engine = replay(vec![observe_after(&app, Some(7), after)]);
    let error = Verb::Click {
        target: TargetSpec::Ref("e99999999999999999999".into()),
        double: false,
        right: false,
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap_err();
    assert_stale_view(&error.text(), &state, &app, false);
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn a_target_refusal_falls_back_to_a_fresh_model_when_the_cached_view_lacks_it() {
    let app = app(1, "Editor");
    let locator = crate::EngineLocator::Match {
        name: Some("Preview".into()),
        role: None,
        text: None,
        within: None,
        nth: None,
        after: None,
    };
    let click = crate::EngineAction::Click {
        count: 1,
        button: crate::PointerButton::Left,
    };
    let target = Target::Locate {
        locator: locator.clone(),
    };
    let error = EngineError {
        code: RefusalCode::ActionNotSupported,
        message: "engine refusal without surface refs".into(),
        candidates: vec![],
        details: Some(serde_json::json!({"node_id": 12, "operation": "click"})),
    };
    let engine = replay(vec![
        RecordedCall {
            call: EngineCall::Act {
                app: app.clone(),
                target,
                action: click,
            },
            result: RecordedResult::Err { error },
        },
        record(
            EngineCall::Model {
                app: app.clone(),
                window: None,
            },
            observation(&app, vec![control(12, "Preview", RoleWord::Item)]).model,
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.record_view(&observation(&app, vec![]).model);
    let deadline = Deadline::standard().unwrap();
    let error = Verb::Click {
        target: TargetSpec::Name {
            name: "Preview".into(),
            role: None,
            qualifier: None,
        },
        double: false,
        right: false,
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap_err();
    assert_eq!(
        error.text(),
        "error action_not_supported: [e1 item Preview] takes no click\n"
    );
    assert_eq!(engine.remaining(), 0);
}
