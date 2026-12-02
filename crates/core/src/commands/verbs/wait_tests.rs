use crate::{
    Change, ChangeSet, Deadline, EngineCall, MemorySessionState, NodeId, RoleWord, SessionState,
    WaitCondition, WaitOutcome,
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

fn replacement_wait() -> (
    crate::AppId,
    WaitOutcome,
    crate::Observation,
    crate::Observation,
) {
    let app = app(1, "Editor");
    let mut before = observation(&app, vec![control(23, "Follow", RoleWord::Button)]);
    before.model.version = 7;
    let mut after = observation(&app, vec![control(23, "Following", RoleWord::Button)]);
    after.model.version = 8;
    let mut outcome = outcome(true, false);
    outcome.changes = ChangeSet {
        from: 7,
        to: 8,
        records: vec![Change::Replaced {
            id: NodeId(23),
            item: control(23, "Following", RoleWord::Button),
        }],
        churn: vec![],
        overflow: false,
    };
    (app, outcome, before, after)
}

fn wait_with_replacement(cached: bool) -> (String, crate::MemorySessionState, crate::ReplayEngine) {
    let (app, outcome, before, after) = replacement_wait();
    let engine = replay(vec![
        wait_call(&app, &outcome),
        record(
            EngineCall::Model {
                app: app.clone(),
                window: None,
            },
            &after.model,
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.set_cursor(&app, 7);
    if cached {
        state.remember_model(&before.model);
    }
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Wait(WaitSpec::Text("Saved".into()))
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap();
    (reply.text().unwrap().into_owned(), state, engine)
}

#[test]
fn a_wait_delta_uses_the_cached_starting_model_for_old_sides() {
    let (text, state, engine) = wait_with_replacement(true);
    assert!(
        text.contains("~ [e1 button Following] was [e1 button Follow]"),
        "{text}"
    );
    assert!(!text.contains("page changed: full view"), "{text}");
    assert_eq!(state.cursor(&app(1, "Editor")), Some(9));
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn a_wait_delta_without_its_starting_model_falls_back_to_the_full_view() {
    let (text, _, engine) = wait_with_replacement(false);
    assert!(text.contains("page changed: full view\n"), "{text}");
    assert!(
        text.contains("app \"Editor\" window \"Window\"\n"),
        "{text}"
    );
    assert!(!text.contains("was [e1 button Follow]"), "{text}");
    assert_eq!(engine.remaining(), 0);
}
