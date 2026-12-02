use serde_json::json;

use crate::{
    Anchor, ChangeSet, ChangesSince, Deadline, EngineAction, EngineCall, EngineError,
    EngineLocator, MemorySessionState, NodeId, PointerButton, RecordedCall, RecordedResult,
    RefusalCode, RoleWord, SessionState, Target,
};

use super::{qualifier::Qualifier, target_spec::TargetSpec, test_support::*, verb::Verb};

fn named(name: &str, role: Option<RoleWord>, qualifier: Option<Qualifier>) -> TargetSpec {
    TargetSpec::Name {
        name: name.into(),
        role,
        qualifier,
    }
}

fn click(target: TargetSpec) -> Verb {
    Verb::Click {
        target,
        double: false,
        right: false,
    }
}

fn save_with(within: Option<Anchor>, after: Option<Anchor>) -> Target {
    Target::Locate {
        locator: EngineLocator::Match {
            name: Some("Save".into()),
            role: Some("button".into()),
            text: None,
            within,
            nth: None,
            after,
        },
    }
}

fn anchor() -> Option<Anchor> {
    Some(Anchor::Text {
        text: "Order 4411".into(),
    })
}

#[test]
fn in_and_after_send_their_text_to_the_engine_and_its_refusals_pass_through() {
    let app = app(1, "Editor");
    let left_click = EngineAction::Click {
        count: 1,
        button: PointerButton::Left,
    };
    let mut calls = vec![];
    for target in [save_with(anchor(), None), save_with(None, anchor())] {
        calls.push(RecordedCall {
            call: EngineCall::Act {
                app: app.clone(),
                target: target.clone(),
                action: left_click.clone(),
            },
            result: RecordedResult::Err {
                error: EngineError {
                    code: RefusalCode::LocateScopeNotFound,
                    message: "no text \"Order 4411\" to look near".into(),
                    candidates: vec![],
                    details: None,
                },
            },
        });
        calls.push(action(&app, target, left_click.clone(), 8, None));
    }
    let engine = replay(calls);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    for qualifier in [
        Qualifier::In("Order 4411".into()),
        Qualifier::After("Order 4411".into()),
    ] {
        let command = || {
            click(named(
                "Save",
                Some(RoleWord::Button),
                Some(qualifier.clone()),
            ))
        };
        assert_eq!(
            command().execute(&mut ctx).unwrap_err().code,
            "locate_scope_not_found"
        );
        command().execute(&mut ctx).unwrap();
    }
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn resolving_a_text_anchor_asks_the_engine_nothing() {
    let app = app(1, "Editor");
    let engine = replay(vec![]);
    let mut state = MemorySessionState::new();
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    let spec = named(
        "Save",
        Some(RoleWord::Button),
        Some(Qualifier::In("Order 4411".into())),
    );
    assert_eq!(
        super::target::resolve(&mut ctx, &app, &spec).unwrap(),
        save_with(anchor(), None)
    );
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn menu_paths_stay_live_and_engine_codes_use_the_wire_name() {
    let app = app(1, "Editor");
    let spec = TargetSpec::Menu(vec!["File".into(), "Export".into(), "PDF".into()]);
    let locator = EngineLocator::MenuPath {
        segments: vec!["File".into(), "Export".into(), "PDF".into()],
    };
    let action_type = EngineAction::Click {
        count: 1,
        button: PointerButton::Left,
    };
    let code = RefusalCode::LocateAmbiguous;
    let engine = replay(vec![
        action(
            &app,
            Target::Locate {
                locator: locator.clone(),
            },
            action_type.clone(),
            8,
            None,
        ),
        RecordedCall {
            call: EngineCall::Act {
                app: app.clone(),
                target: Target::Locate { locator },
                action: action_type,
            },
            result: RecordedResult::Err {
                error: EngineError {
                    code,
                    message: "not unique".into(),
                    candidates: vec![NodeId(44), NodeId(45)],
                    details: None,
                },
            },
        },
        record(
            EngineCall::Model {
                app: app.clone(),
                window: None,
            },
            observation(
                &app,
                vec![
                    control(44, "One", RoleWord::Button),
                    control(45, "Two", RoleWord::Button),
                ],
            )
            .model,
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    click(spec.clone()).execute(&mut ctx).unwrap();
    let error = click(spec).execute(&mut ctx).unwrap_err();
    assert_eq!(json!(error.code), json!(code));
    assert_eq!(
        error.message,
        "2 controls match \"File > Export > PDF\": [e1 button One], [e2 button Two]"
    );
    assert_eq!(engine.remaining(), 0);
}

fn item_locator(name: &str, nth: Option<u32>) -> EngineLocator {
    EngineLocator::Match {
        name: Some(name.into()),
        role: Some("button".into()),
        text: None,
        within: None,
        nth,
        after: None,
    }
}

fn refused(call: EngineCall, code: RefusalCode) -> RecordedCall {
    RecordedCall {
        call,
        result: RecordedResult::Err {
            error: EngineError {
                code,
                message: "refused".into(),
                candidates: vec![],
                details: None,
            },
        },
    }
}

#[test]
fn read_resolves_names_through_the_engines_locate() {
    let app = app(1, "Editor");
    let locate = |name: &str, nth| EngineCall::Locate {
        app: app.clone(),
        locator: item_locator(name, nth),
    };
    let engine = replay(vec![
        refused(locate("Unknown", None), RefusalCode::LocateNotFound),
        record(locate("Item", None), vec![NodeId(12), NodeId(13)]),
        record(
            EngineCall::Model {
                app: app.clone(),
                window: None,
            },
            observation(
                &app,
                vec![
                    control(12, "First", RoleWord::Button),
                    control(13, "Second", RoleWord::Button),
                ],
            )
            .model,
        ),
        refused(locate("Item", Some(3)), RefusalCode::LocateNthOutOfRange),
        record(locate("Item", Some(2)), vec![NodeId(13)]),
        record(
            EngineCall::Read {
                app: app.clone(),
                scope: Some(NodeId(13)),
            },
            json!({ "text": "second" }),
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    let read = |name, qualifier| Verb::Read(Some(named(name, Some(RoleWord::Button), qualifier)));
    assert_eq!(
        read("Unknown", None).execute(&mut ctx).unwrap_err().code,
        "locate_not_found"
    );
    let error = read("Item", None).execute(&mut ctx).unwrap_err();
    assert_eq!(error.code, "locate_ambiguous");
    assert_eq!(error.details.unwrap()["candidates"], json!(["e1", "e2"]));
    assert_eq!(
        read("Item", Some(Qualifier::Nth(3)))
            .execute(&mut ctx)
            .unwrap_err()
            .code,
        "locate_nth_out_of_range"
    );
    let reply = read("Item", Some(Qualifier::Nth(2)))
        .execute(&mut ctx)
        .unwrap();
    assert_eq!(reply.data()["text"], "second");
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn a_stale_ref_with_a_cursor_and_no_visible_changes_attaches_the_current_view() {
    let app = app(1, "Editor");
    let mut seen = observation(&app, vec![control(12, "Save", RoleWord::Button)]);
    seen.model.version = 8;
    seen.changes = Some(ChangesSince::Changes(ChangeSet {
        from: 7,
        to: 8,
        records: vec![],
        churn: vec![],
        overflow: false,
    }));
    let engine = replay(vec![record(
        EngineCall::Observe {
            app: app.clone(),
            window: None,
            since: Some(7),
        },
        seen,
    )]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.seed_cursor(&app, 7);
    let deadline = Deadline::standard().unwrap();
    let error = click(TargetSpec::Ref("e9".into()))
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap_err();
    let text = error.text();
    assert!(text.starts_with("error stale_ref: e9 is gone\n"), "{text}");
    assert!(
        text.contains("app \"Editor\" window \"Window\"\n"),
        "{text}"
    );
    assert!(text.contains("[e1 button Save]"), "{text}");
    assert!(!text.contains("no visible page change"), "{text}");
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn a_reused_pid_is_another_app_instance_and_the_ref_is_refused_before_delivery() {
    let old = app(1, "Editor");
    let mut reused = old.clone();
    reused.started_ms += 1;
    let engine = replay(vec![]);
    let mut state = MemorySessionState::new();
    state.number(&crate::RefOwner {
        app: old,
        id: NodeId(12),
    });
    state.set_current_app(&reused);
    let deadline = Deadline::standard().unwrap();
    let error = click(TargetSpec::Ref("e1".into()))
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap_err();
    assert_eq!(error.code, "ref_other_app");
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn owner_numbers_are_scoped_to_the_app_instance() {
    let old = app(1, "Editor");
    let mut reused = old.clone();
    reused.started_ms += 1;
    let mut state = MemorySessionState::new();
    let first = state.number(&crate::RefOwner {
        app: old.clone(),
        id: NodeId(12),
    });
    let second = state.number(&crate::RefOwner {
        app: reused.clone(),
        id: NodeId(12),
    });
    assert_ne!(first, second);
    assert_eq!(
        state.existing(&crate::RefOwner {
            app: reused,
            id: NodeId(12)
        }),
        Some(second)
    );
}
