use crate::{
    Deadline, Delivery, EngineAction, EngineCall, EngineError, MemorySessionState, NodeId,
    PointerButton, RecordedCall, RecordedResult, RefNumber, RefusalCode, RoleWord, SessionState,
    Target,
};
use serde_json::json;

use super::{snap_options::SnapOptions, target_spec::TargetSpec, test_support::*, verb::Verb};

#[test]
fn open_focuses_selected_window_and_snap_reuses_current_app() {
    let app = app(1, "Editor");
    let engine = replay(vec![
        record(
            EngineCall::Launch {
                name: app.name.clone(),
            },
            &app,
        ),
        windows(&app),
        record(
            EngineCall::Focus {
                app: app.clone(),
                window: NodeId(10),
            },
            Delivery::Delivered,
        ),
        observed(
            &app,
            Some(NodeId(10)),
            vec![control(12, "Save", RoleWord::Button)],
        ),
        observed(&app, None, vec![control(12, "Save", RoleWord::Button)]),
    ]);
    let mut state = MemorySessionState::new();
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    let open = Verb::Open {
        name: Some(app.name.clone()),
        window: Some(1),
    }
    .execute(&mut ctx)
    .unwrap()
    .data();
    let snap = Verb::Snap(SnapOptions::default())
        .execute(&mut ctx)
        .unwrap()
        .data();
    let at = "/view/windows/0/body/items/0/ref";
    assert_eq!(open.pointer(at).unwrap(), "e1");
    assert_eq!(snap.pointer(at).unwrap(), "e1");
    assert_eq!(state.cursor(&app), Some(7));
    assert_eq!(state.current_app(), Some(app));
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn app_priority_is_explicit_exact_then_insensitive_then_session_then_frontmost() {
    let first = app(1, "Editor");
    let exact = app(2, "EDITOR");
    let engine = replay(vec![
        record(EngineCall::Apps, [&first, &exact]),
        observed(&exact, None, vec![]),
        record(EngineCall::Apps, [&first, &exact]),
        observed(&first, None, vec![]),
        observed(&first, None, vec![]),
        record(EngineCall::Apps, [&exact, &first]),
        observed(&exact, None, vec![]),
        record(EngineCall::Apps, [&exact, &first]),
    ]);
    let mut state = MemorySessionState::new();
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    ctx.session.set_current_app(&first);
    for (explicit, expected) in [
        (Some("EDITOR"), &exact),
        (Some("editor"), &first),
        (None, &first),
    ] {
        ctx.app = explicit;
        Verb::Snap(SnapOptions::default())
            .execute(&mut ctx)
            .unwrap();
        assert_eq!(ctx.session.current_app().as_ref(), Some(expected));
    }
    let mut fresh = MemorySessionState::new();
    let mut ctx = context(&engine, &mut fresh, &deadline);
    Verb::Snap(SnapOptions::default())
        .execute(&mut ctx)
        .unwrap();
    assert_eq!(ctx.session.current_app(), Some(exact));
    ctx.app = Some("Misspelled");
    let error = Verb::Snap(SnapOptions::default())
        .execute(&mut ctx)
        .unwrap_err();
    assert_eq!(error.code, "app_not_found");
    assert!(error.message.contains("EDITOR, Editor"));
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn snapshot_refs_are_session_wide_and_move_the_action_cursor() {
    let first = app(1, "Editor");
    let other = app(2, "Other");
    let engine = replay(vec![
        observed(&first, None, vec![control(12, "Save", RoleWord::Button)]),
        action(
            &first,
            Target::Id { id: NodeId(12) },
            EngineAction::Click {
                count: 2,
                button: PointerButton::Right,
            },
            8,
            None,
        ),
        record(
            EngineCall::Observe {
                app: first.clone(),
                window: None,
                since: Some(7),
            },
            {
                let mut observation =
                    observation(&first, vec![control(12, "Save", RoleWord::Button)]);
                observation.model.version = 8;
                observation
            },
        ),
        observed(&other, None, vec![control(12, "Do", RoleWord::Button)]),
        observed(&other, None, vec![control(12, "Do", RoleWord::Button)]),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&first);
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    Verb::Snap(SnapOptions::default())
        .execute(&mut ctx)
        .unwrap();
    let click = |text: &str| Verb::Click {
        target: TargetSpec::Ref(text.into()),
        double: true,
        right: true,
    };
    assert_eq!(
        click("e1x").execute(&mut ctx).unwrap_err().code,
        "ref_malformed"
    );
    assert_eq!(click("e9").execute(&mut ctx).unwrap_err().code, "stale_ref");
    assert_eq!(
        click("e99999999999999999999")
            .execute(&mut ctx)
            .unwrap_err()
            .code,
        "stale_ref"
    );
    assert_eq!(
        click("e012").execute(&mut ctx).unwrap_err().code,
        "ref_malformed"
    );
    click("e1").execute(&mut ctx).unwrap();
    assert_eq!(ctx.session.cursor(&first), Some(8));
    ctx.session.set_current_app(&other);
    let error = click("e1").execute(&mut ctx).unwrap_err();
    assert_eq!(error.code, "ref_other_app");
    assert_eq!(error.hint.as_deref(), Some("deskref open \"Editor\""));
    let reply = Verb::Snap(SnapOptions::default())
        .execute(&mut ctx)
        .unwrap()
        .data();
    assert_eq!(
        reply.pointer("/view/windows/0/body/items/0/ref").unwrap(),
        "e2"
    );
    assert_eq!(ctx.session.owner(RefNumber(1)).unwrap().app, first);
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn open_without_an_app_lists_windows_in_engine_order() {
    let a = app(1, "Front");
    let b = app(2, "Behind");
    let engine = replay(vec![
        record(EngineCall::Apps, [&a, &b]),
        windows(&a),
        windows(&b),
    ]);
    let mut state = MemorySessionState::new();
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Open {
        name: None,
        window: None,
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap()
    .data();
    assert_eq!(reply["apps"][0]["app"]["name"], "Front");
    assert_eq!(reply["apps"][1]["windows"][0]["id"], 10);
    assert_eq!(state.current_app(), None);
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn open_lists_other_apps_when_one_window_lookup_fails() {
    let first = app(1, "Front");
    let second = app(2, "Slow");
    let third = app(3, "Behind");
    let engine = replay(vec![
        record(EngineCall::Apps, [&first, &second, &third]),
        windows(&first),
        RecordedCall {
            call: EngineCall::Windows {
                app: second.clone(),
            },
            result: RecordedResult::Err {
                error: EngineError {
                    code: RefusalCode::AppUnresponsive,
                    message: "window lookup stalled".into(),
                    candidates: Vec::new(),
                    details: None,
                },
            },
        },
        windows(&third),
    ]);
    let mut state = MemorySessionState::new();
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Open {
        name: None,
        window: None,
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap()
    .data();
    let apps = reply["apps"].as_array().unwrap();
    assert_eq!(apps.len(), 3);
    assert_eq!(
        apps[1],
        json!({
            "app": second,
            "windows": null,
            "error": {"code": "app_unresponsive", "message": "window lookup stalled"},
        })
    );
    for (entry, app) in [(&apps[0], first), (&apps[2], third)] {
        assert_eq!(entry["app"], json!(app));
        assert_eq!(entry["windows"][0]["id"], 10);
        assert!(entry.get("error").is_none());
    }
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn a_surface_stale_ref_tail_moves_the_cursor_without_changing_the_app() {
    let app = app(1, "Editor");
    let mut tail = observation(&app, vec![control(12, "Save", RoleWord::Button)]);
    tail.model.version = 9;
    tail.changes = Some(crate::ChangesSince::Gone);
    let engine = replay(vec![record(
        EngineCall::Observe {
            app: app.clone(),
            window: None,
            since: Some(7),
        },
        tail,
    )]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.seed_cursor(&app, 7);
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    let error = Verb::Click {
        target: TargetSpec::Ref("e1".into()),
        double: false,
        right: false,
    }
    .execute(&mut ctx)
    .unwrap_err();
    assert_eq!(error.code, "stale_ref");
    assert!(error.text().contains("app \"Editor\" window \"Window\""));
    assert_eq!(ctx.session.cursor(&app), Some(9));
    assert_eq!(ctx.session.current_app(), Some(app));
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn an_engine_stale_ref_tail_moves_the_cursor_without_changing_the_app() {
    let app = app(1, "Editor");
    let target = Target::Id { id: NodeId(12) };
    let click = EngineAction::Click {
        count: 1,
        button: PointerButton::Left,
    };
    let mut tail = observation(&app, vec![control(13, "Open", RoleWord::Button)]);
    tail.model.version = 9;
    tail.changes = Some(crate::ChangesSince::Changes(crate::ChangeSet {
        from: 7,
        to: 9,
        records: vec![],
        churn: vec![],
        overflow: false,
    }));
    let engine = replay(vec![
        record(
            EngineCall::Model {
                app: app.clone(),
                window: None,
            },
            observation(&app, vec![control(12, "Save", RoleWord::Button)]).model,
        ),
        RecordedCall {
            call: EngineCall::Act {
                app: app.clone(),
                target: target.clone(),
                action: click,
            },
            result: RecordedResult::Err {
                error: EngineError {
                    code: RefusalCode::StaleRef,
                    message: "the element is gone".into(),
                    candidates: vec![],
                    details: None,
                },
            },
        },
        record(
            EngineCall::Observe {
                app: app.clone(),
                window: None,
                since: Some(7),
            },
            tail,
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.seed_cursor(&app, 7);
    let number = state.number(&crate::RefOwner {
        app: app.clone(),
        id: NodeId(12),
    });
    state.remember_ref_identity(number, "[e1 button Save]".into());
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    let error = Verb::Click {
        target: TargetSpec::Ref("e1".into()),
        double: false,
        right: false,
    }
    .execute(&mut ctx)
    .unwrap_err();
    assert_eq!(error.code, "stale_ref");
    assert_eq!(error.message, "the element is gone (was [e1 button Save])");
    let text = error.text();
    assert!(text.contains("app \"Editor\" window \"Window\""), "{text}");
    assert!(text.contains("[e2 button Open]"), "{text}");
    assert!(!text.contains("no visible page change"), "{text}");
    assert_eq!(ctx.session.cursor(&app), Some(9));
    assert_eq!(ctx.session.current_app(), Some(app));
    assert_eq!(engine.remaining(), 0);
}
