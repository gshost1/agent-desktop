use crate::{
    Deadline, EngineCall, EngineError, MemorySessionState, NodeId, RecordedCall, RecordedResult,
    RefOwner, RefusalCode, RoleWord, SessionState, Target,
};

use super::super::{target_spec::TargetSpec, test_support::*, verb::Verb};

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
    state.set_cursor(&app, 7);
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
