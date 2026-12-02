use crate::{Deadline, EngineCall, MemorySessionState, NodeId, RefOwner, RoleWord, SessionState};

use super::super::{target_spec::TargetSpec, test_support::*, verb::Verb};

#[test]
fn select_refuses_a_button_before_any_input_is_delivered() {
    let app = app(1, "Editor");
    let engine = replay(vec![record(
        EngineCall::Model {
            app: app.clone(),
            window: None,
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
                window: None,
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
