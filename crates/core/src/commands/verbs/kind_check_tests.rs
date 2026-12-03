use crate::{
    Deadline, EngineCall, EngineLocator, MemorySessionState, NodeId, RefOwner, RoleWord,
    SessionState,
};

use super::super::{target_spec::TargetSpec, test_support::*, verb::Verb};

#[test]
fn select_refuses_a_button_before_any_input_is_delivered() {
    let app = app(1, "Editor");
    let engine = replay(vec![record(
        EngineCall::Model {
            app: app.clone(),
            window: Some(NodeId(12)),
        },
        observation(&app, vec![control(12, "Save", RoleWord::Button)]).model,
    )]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    assert_eq!(
        state.number(&RefOwner {
            app,
            id: NodeId(12)
        }),
        crate::RefNumber(1)
    );
    let deadline = Deadline::standard().unwrap();
    let error = Verb::Select {
        target: TargetSpec::Ref("e1".into()),
        option: "Save".into(),
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap_err();
    assert_eq!(error.code, "target_kind");
    assert_eq!(error.message, "select takes a select, not a button");
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn check_and_uncheck_refuse_a_button_before_any_input_is_delivered() {
    for (verb, name) in [(true, "check"), (false, "uncheck")] {
        let app = app(1, "Editor");
        let engine = replay(vec![record(
            EngineCall::Model {
                app: app.clone(),
                window: Some(NodeId(12)),
            },
            observation(&app, vec![control(12, "Save", RoleWord::Button)]).model,
        )]);
        let mut state = MemorySessionState::new();
        state.set_current_app(&app);
        assert_eq!(
            state.number(&RefOwner {
                app,
                id: NodeId(12)
            }),
            crate::RefNumber(1)
        );
        let deadline = Deadline::standard().unwrap();
        let target = TargetSpec::Ref("e1".into());
        let step = if verb {
            Verb::Check(target)
        } else {
            Verb::Uncheck(target)
        };
        let error = step
            .execute(&mut context(&engine, &mut state, &deadline))
            .unwrap_err();
        assert_eq!(error.code, "target_kind");
        assert_eq!(
            error.message,
            format!("{name} takes a checkbox, switch, menu item, disclosure or row, not a button")
        );
        assert_eq!(engine.remaining(), 0);
    }
}

#[test]
fn an_explicit_wrong_role_is_refused_before_the_engine_is_asked() {
    let engine = replay(vec![]);
    let mut state = MemorySessionState::new();
    let deadline = Deadline::standard().unwrap();
    let error = Verb::Check(TargetSpec::Name {
        name: "Save".into(),
        role: Some(RoleWord::Button),
        qualifier: None,
    })
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap_err();
    assert_eq!(error.code, "target_kind");
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn an_plain_menuitem_is_refused_before_check_input_is_delivered() {
    let app = app(1, "Editor");
    let engine = replay(vec![record(
        EngineCall::Model {
            app: app.clone(),
            window: Some(NodeId(12)),
        },
        observation(&app, vec![control(12, "Quit", RoleWord::Menuitem)]).model,
    )]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.number(&RefOwner {
        app,
        id: NodeId(12),
    });
    let deadline = Deadline::standard().unwrap();
    let error = Verb::Check(TargetSpec::Ref("e1".into()))
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap_err();
    assert_eq!(error.code, "target_kind");
    assert_eq!(
        error.message,
        "check takes a checkbox, switch, menu item, disclosure or row, not a menu item"
    );
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn a_menuitem_with_positive_checkability_evidence_is_checked() {
    let app = app(1, "Editor");
    let mut item = control(12, "Show Ruler", RoleWord::Menuitem);
    let crate::Item::Control(control) = &mut item else {
        unreachable!()
    };
    control.value = Some("0".into());
    let mut calls = vec![record(
        EngineCall::Model {
            app: app.clone(),
            window: Some(NodeId(12)),
        },
        observation(&app, vec![item]).model,
    )];
    calls.push(action(
        &app,
        crate::Target::Id { id: NodeId(12) },
        crate::EngineAction::SetChecked { checked: true },
        8,
        None,
    ));
    let engine = replay(calls);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.number(&RefOwner {
        app,
        id: NodeId(12),
    });
    let deadline = Deadline::standard().unwrap();
    Verb::Check(TargetSpec::Ref("e1".into()))
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap();
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn a_named_control_absent_from_the_model_is_not_sent_input() {
    let app = app(1, "Editor");
    let locator = EngineLocator::Match {
        name: Some("Edit".into()),
        role: None,
        text: None,
        within: None,
        nth: None,
        after: None,
    };
    let engine = replay(vec![
        record(
            EngineCall::Locate {
                app: app.clone(),
                locator,
            },
            vec![NodeId(12)],
        ),
        record(
            EngineCall::Model {
                app: app.clone(),
                window: Some(NodeId(12)),
            },
            observation(&app, vec![]).model,
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    let deadline = Deadline::standard().unwrap();
    let error = Verb::Check(TargetSpec::Name {
        name: "Edit".into(),
        role: None,
        qualifier: None,
    })
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap_err();
    assert_eq!(error.code, "locate_not_found");
    assert_eq!(error.message, "no control matches \"Edit\"");
    assert_eq!(error.hint.as_deref(), Some("deskref snap"));
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn a_ref_absent_from_the_model_is_stale_and_not_sent_input() {
    let app = app(1, "Editor");
    let mut current = observation(&app, vec![]);
    current.model.version = 9;
    let engine = replay(vec![
        record(
            EngineCall::Model {
                app: app.clone(),
                window: Some(NodeId(12)),
            },
            observation(&app, vec![]).model,
        ),
        record(
            EngineCall::Observe {
                app: app.clone(),
                window: None,
                since: None,
            },
            current,
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    let number = state.number(&RefOwner {
        app: app.clone(),
        id: NodeId(12),
    });
    state.remember_ref_identity(number, "[e1 checkbox Edit]".into());
    let deadline = Deadline::standard().unwrap();
    let error = Verb::Check(TargetSpec::Ref("e1".into()))
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap_err();
    assert_eq!(error.code, "stale_ref");
    assert_eq!(error.message, "e1 is gone (was [e1 checkbox Edit])");
    assert!(
        error.text().contains("app \"Editor\" window \"Window\""),
        "{}",
        error.text()
    );
    assert_eq!(state.cursor(&app), Some(9));
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn pre_resolution_ambiguity_prints_candidates_as_control_tokens() {
    let app = app(1, "Editor");
    let locator = EngineLocator::Match {
        name: Some("Size".into()),
        role: None,
        text: None,
        within: None,
        nth: None,
        after: None,
    };
    let engine = replay(vec![
        record(
            EngineCall::Locate {
                app: app.clone(),
                locator,
            },
            vec![NodeId(12), NodeId(13)],
        ),
        record(
            EngineCall::Model {
                app: app.clone(),
                window: None,
            },
            observation(
                &app,
                vec![
                    control(12, "Small", RoleWord::Select),
                    control(13, "Large", RoleWord::Select),
                ],
            )
            .model,
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    let deadline = Deadline::standard().unwrap();
    let error = Verb::Select {
        target: TargetSpec::Name {
            name: "Size".into(),
            role: None,
            qualifier: None,
        },
        option: "small".into(),
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap_err();
    assert_eq!(error.code, "locate_ambiguous");
    assert_eq!(
        error.message,
        "2 controls match \"Size\": [e1 select Small], [e2 select Large]"
    );
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn a_surface_target_kind_error_prints_the_pinned_notes() {
    let engine = replay(vec![]);
    let mut state = MemorySessionState::new();
    state.add_note("order 4411").unwrap();
    let deadline = Deadline::standard().unwrap();
    let error = Verb::Check(TargetSpec::Name {
        name: "Save".into(),
        role: Some(RoleWord::Button),
        qualifier: None,
    })
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap_err();
    assert_eq!(error.code, "target_kind");
    assert_eq!(
        error.text(),
        "error target_kind: check takes a checkbox, switch, menu item, disclosure or row, not a button\nnotes: order 4411\n"
    );
}
