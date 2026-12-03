use crate::{
    AppId, Block, BlockKind, Change, ChangeSet, Deadline, EngineCall, EngineError,
    MemorySessionState, NodeId, RecordedCall, RecordedResult, RefusalCode, ReplayEngine, RoleWord,
    SessionState, WaitCondition, WaitOutcome, WindowKind, WindowModel,
};

use super::super::{test_support::*, verb::Verb, wait_spec::WaitSpec};

fn outcome() -> WaitOutcome {
    WaitOutcome {
        met: false,
        version: 8,
        elapsed_ms: 100,
        changes: ChangeSet {
            from: 7,
            to: 8,
            records: vec![Change::Replaced {
                id: NodeId(23),
                item: control(23, "Following", RoleWord::Button),
            }],
            churn: vec![],
            overflow: false,
        },
        model: None,
    }
}

fn wait_call(app: &AppId, outcome: &WaitOutcome) -> RecordedCall {
    record(
        EngineCall::Wait {
            app: app.clone(),
            condition: WaitCondition::Text {
                text: "Saved".into(),
            },
        },
        outcome,
    )
}

fn failed_observe(app: &AppId, code: RefusalCode) -> RecordedCall {
    RecordedCall {
        call: EngineCall::Observe {
            app: app.clone(),
            window: None,
            since: Some(7),
        },
        result: RecordedResult::Err {
            error: EngineError {
                code,
                message: "the read failed".into(),
                candidates: vec![],
                details: None,
            },
        },
    }
}

fn failing_wait(code: RefusalCode) -> (String, MemorySessionState, ReplayEngine) {
    let app = app(1, "Editor");
    let outcome = outcome();
    let engine = replay(vec![wait_call(&app, &outcome), failed_observe(&app, code)]);
    let mut before = observation(&app, vec![control(23, "Follow", RoleWord::Button)]);
    before.model.version = 7;
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.record_view(&before.model);
    let deadline = Deadline::standard().unwrap();
    let error = Verb::Wait(WaitSpec::Text("Saved".into()))
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap_err();
    (error.text(), state, engine)
}

fn assert_wait_delta_survives(code: RefusalCode) {
    let (text, state, engine) = failing_wait(code);
    assert!(
        text.contains("error wait_timeout: \"Saved\" did not appear in 5s\n"),
        "{text}"
    );
    assert!(
        text.contains("~ [e1 button Following] was [e1 button Follow]"),
        "{text}"
    );
    assert!(!text.contains("page changed: view unavailable"), "{text}");
    assert_eq!(state.cursor(&app(1, "Editor")), Some(7));
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn a_wait_timeout_observation_failure_still_prints_the_wait_delta() {
    assert_wait_delta_survives(RefusalCode::Timeout);
}

#[test]
fn an_unresponsive_observation_failure_still_prints_the_wait_delta() {
    assert_wait_delta_survives(RefusalCode::AppUnresponsive);
}

#[test]
fn a_wait_observation_failure_without_the_start_model_is_unavailable() {
    let app = app(1, "Editor");
    let mut outcome = outcome();
    outcome.changes.records = vec![Change::WindowOpened {
        window: WindowModel {
            id: NodeId(50),
            kind: WindowKind::Sheet,
            title: "Save".into(),
            on_screen: true,
            body: Block {
                id: NodeId(51),
                kind: BlockKind::Group,
                label: None,
                items: vec![control(52, "Save", RoleWord::Button)],
                rows_below: None,
            },
        },
    }];
    let engine = replay(vec![
        wait_call(&app, &outcome),
        failed_observe(&app, RefusalCode::Timeout),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.seed_cursor(&app, 7);
    let deadline = Deadline::standard().unwrap();
    let error = Verb::Wait(WaitSpec::Text("Saved".into()))
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap_err();
    let text = error.text();
    assert!(text.contains("opened sheet \"Save\":"), "{text}");
    assert!(text.contains("[e1 button Save]"), "{text}");
    assert!(text.contains("page changed: view unavailable\n"), "{text}");
    assert_eq!(state.cursor(&app), Some(7));
    assert_eq!(engine.remaining(), 0);
}
