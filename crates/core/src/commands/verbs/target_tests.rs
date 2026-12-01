use serde_json::json;

use crate::{
    Deadline, EngineAction, EngineCall, EngineError, EngineLocator, MemorySessionState, NodeId,
    PointerButton, RecordedCall, RecordedResult, RefusalCode, RoleWord, SessionState, Target,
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

#[test]
fn anchor_refusals_and_locator_fields_precede_delivery() {
    let app = app(1, "Editor");
    let mut calls = vec![];
    for (within, after) in [(Some(NodeId(40)), None), (None, Some(NodeId(40)))] {
        calls.push(search(&app, "Anchor", vec![]));
        calls.push(search(
            &app,
            "Anchor",
            vec![hit(None, true), hit(None, false)],
        ));
        calls.push(search(
            &app,
            "Anchor",
            vec![hit(Some(40), true), hit(None, true), hit(Some(41), true)],
        ));
        calls.push(search(&app, "Anchor", vec![hit(Some(40), false)]));
        calls.push(action(
            &app,
            Target::Locate {
                locator: EngineLocator::Match {
                    name: Some("Save".into()),
                    role: Some("button".into()),
                    text: None,
                    within,
                    nth: None,
                    after,
                },
            },
            EngineAction::Click {
                count: 1,
                button: PointerButton::Left,
            },
            8,
            None,
        ));
    }
    let engine = replay(calls);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    for qualifier in [
        Qualifier::In("Anchor".into()),
        Qualifier::After("Anchor".into()),
    ] {
        let command = || {
            click(named(
                "Save",
                Some(RoleWord::Button),
                Some(qualifier.clone()),
            ))
        };
        for _ in 0..2 {
            assert_eq!(
                command().execute(&mut ctx).unwrap_err().code,
                "locate_scope_not_found"
            );
        }
        let error = command().execute(&mut ctx).unwrap_err();
        assert_eq!(error.code, "locate_ambiguous");
        assert_eq!(error.details.unwrap()["candidates"], json!(["e1", "e2"]));
        command().execute(&mut ctx).unwrap();
    }
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn anchors_resolve_the_only_hit_with_an_id() {
    let app = app(1, "Editor");
    let engine = replay(vec![
        search(&app, "Anchor", vec![hit(None, true), hit(Some(40), false)]),
        search(&app, "Anchor", vec![hit(Some(40), false), hit(None, true)]),
    ]);
    let mut state = MemorySessionState::new();
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    for (qualifier, within, after) in [
        (Qualifier::In("Anchor".into()), Some(NodeId(40)), None),
        (Qualifier::After("Anchor".into()), None, Some(NodeId(40))),
    ] {
        let spec = named("Save", None, Some(qualifier));
        assert_eq!(
            super::target::resolve(&mut ctx, &app, &spec).unwrap(),
            Target::Locate {
                locator: EngineLocator::Match {
                    name: Some("Save".into()),
                    role: None,
                    text: None,
                    within,
                    nth: None,
                    after,
                },
            }
        );
    }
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
    let code = RefusalCode::AmbiguousTarget;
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
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    click(spec.clone()).execute(&mut ctx).unwrap();
    let error = click(spec).execute(&mut ctx).unwrap_err();
    assert_eq!(json!(error.code), json!(code));
    assert_eq!(error.message, "not unique; candidates: e1, e2");
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn read_resolves_name_errors_nth_and_success_in_model_order() {
    let app = app(1, "Editor");
    let model = || {
        observation(
            &app,
            vec![
                control(12, "Item", RoleWord::Button),
                control(13, "Item", RoleWord::Button),
            ],
        )
        .model
    };
    let mut calls = (0..4)
        .map(|_| {
            record(
                EngineCall::Model {
                    app: app.clone(),
                    window: None,
                },
                model(),
            )
        })
        .collect::<Vec<_>>();
    calls.push(record(
        EngineCall::Read {
            app: app.clone(),
            scope: Some(NodeId(13)),
        },
        "second",
    ));
    let engine = replay(calls);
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
