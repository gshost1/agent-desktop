use crate::{Deadline, MemorySessionState, RoleWord, SessionState};

use super::super::{test_support::*, verb::Verb, wait_spec::WaitSpec};

#[test]
fn a_wait_with_a_carried_outcome_model_makes_no_read_calls() {
    let app = app(1, "Editor");
    let mut before = observation(&app, vec![control(12, "Save", RoleWord::Button)]).model;
    before.version = 7;
    let mut after = before.clone();
    after.version = 8;
    let engine = counting_engine(&before, &after);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.record_view(&before);
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Wait(WaitSpec::Text("Saved".into()))
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap();

    assert!(
        reply
            .text()
            .unwrap()
            .starts_with("ok wait --text \"Saved\"\n")
    );
    assert_eq!(engine.read_counts(), (0, 0));
    assert_eq!(state.cursor(&app), Some(8));
    assert_eq!(state.model(&app, 8), Some(after));
}

#[test]
fn a_wait_without_a_carried_outcome_model_observes_the_reply_view() {
    let app = app(1, "Editor");
    let mut before = observation(&app, vec![control(12, "Save", RoleWord::Button)]).model;
    before.version = 7;
    let mut after = before.clone();
    after.version = 8;
    let engine = counting_engine_without_models(&before, &after);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.record_view(&before);
    let deadline = Deadline::standard().unwrap();
    Verb::Wait(WaitSpec::Text("Saved".into()))
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap();

    assert_eq!(engine.read_counts(), (0, 1));
    assert_eq!(state.cursor(&app), Some(8));
}
