use crate::{
    ChangeSet, Deadline, EngineCall, MemorySessionState, RoleWord, SessionState, WaitCondition,
    WaitOutcome,
};

use super::super::{test_support::*, verb::Verb, wait_spec::WaitSpec};

fn outcome(met: bool, overflow: bool) -> WaitOutcome {
    WaitOutcome {
        met,
        version: 9,
        elapsed_ms: 150,
        changes: ChangeSet {
            from: 7,
            to: 9,
            records: Vec::new(),
            churn: Vec::new(),
            overflow,
        },
    }
}

fn wait_call(app: &crate::AppId, outcome: &WaitOutcome) -> crate::RecordedCall {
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

#[test]
fn a_met_wait_moves_the_cursor_to_its_outcome_version() {
    let app = app(1, "Editor");
    let outcome = outcome(true, false);
    let engine = replay(vec![wait_call(&app, &outcome)]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.set_cursor(&app, 7);
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    Verb::Wait(WaitSpec::Text("Saved".into()))
        .execute(&mut ctx)
        .unwrap();
    assert_eq!(ctx.session.cursor(&app), Some(9));
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn a_timed_out_wait_moves_the_cursor_to_its_outcome_version() {
    let app = app(1, "Editor");
    let outcome = outcome(false, false);
    let engine = replay(vec![wait_call(&app, &outcome)]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.set_cursor(&app, 7);
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    let error = Verb::Wait(WaitSpec::Text("Saved".into()))
        .execute(&mut ctx)
        .unwrap_err();
    assert_eq!(error.code, "wait_timeout");
    assert_eq!(ctx.session.cursor(&app), Some(9));
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn an_overflowing_wait_change_set_prints_the_full_view() {
    let app = app(1, "Editor");
    let outcome = outcome(true, true);
    let mut model = observation(&app, vec![control(12, "Save", RoleWord::Button)]).model;
    model.version = 9;
    let engine = replay(vec![
        wait_call(&app, &outcome),
        record(
            EngineCall::Model {
                app: app.clone(),
                window: None,
            },
            &model,
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.set_cursor(&app, 7);
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    let reply = Verb::Wait(WaitSpec::Text("Saved".into()))
        .execute(&mut ctx)
        .unwrap();
    let text = reply.text().unwrap();
    assert!(
        text.starts_with("ok wait --text \"Saved\"\ntoo many changes: full view\napp \"Editor\" window \"Window\"\n"),
        "{text}"
    );
    assert!(text.contains("[e1 button Save]"), "{text}");
    assert!(!text.contains("no visible page change"), "{text}");
    assert_eq!(ctx.session.cursor(&app), Some(9));
    assert_eq!(engine.remaining(), 0);
}
