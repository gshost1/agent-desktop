use crate::{Deadline, MemorySessionState, NodeId, RefOwner, RoleWord, SessionState};

use super::super::{target_spec::TargetSpec, test_support::*, verb::Verb};

#[test]
fn a_click_with_a_carried_outcome_model_makes_no_read_calls() {
    let app = app(1, "Editor");
    let mut before = observation(&app, vec![control(12, "Save", RoleWord::Button)]).model;
    before.version = 7;
    let mut after = before.clone();
    after.version = 8;
    let engine = counting_engine(&before, &after);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.record_view(&before);
    state.number(&RefOwner {
        app: app.clone(),
        id: NodeId(12),
    });
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Click {
        target: TargetSpec::Ref("e1".into()),
        double: false,
        right: false,
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap();

    assert!(
        reply
            .text()
            .unwrap()
            .starts_with("ok click [e1 button Save]\n")
    );
    assert_eq!(engine.read_counts(), (0, 0));
    assert_eq!(state.cursor(&app), Some(8));
    assert_eq!(state.model(&app, 8), Some(after));
}
