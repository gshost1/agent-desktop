use crate::{
    ActionOutcome, ChangeSet, ChangesSince, Deadline, Delivery, EngineCall, MemorySessionState,
    NodeId, RoleWord, SessionState, Settle, Target,
};

use super::super::{test_support::*, verb::Verb};

fn outcome(target: u64) -> ActionOutcome {
    ActionOutcome {
        target: NodeId(target),
        delivery: Delivery::Delivered,
        settle: Settle::Quiet { ms: 1 },
        changes: ChangeSet {
            from: 7,
            to: 8,
            records: vec![],
            churn: vec![],
            overflow: false,
        },
        readback: None,
    }
}

fn fallback_type(focused: bool) -> (String, crate::ReplayEngine) {
    let app = app(1, "Editor");
    let mut before = observation(&app, vec![control(13, "Email", RoleWord::Textbox)]);
    before.model.version = 7;
    before.model.focused = None;
    let mut after = observation(&app, vec![control(13, "Email", RoleWord::Textbox)]);
    after.model.version = 8;
    after.model.focused = focused.then_some(NodeId(13));
    after.changes = Some(ChangesSince::Changes(outcome(13).changes));
    let engine = replay(vec![
        record(
            EngineCall::Model {
                app: app.clone(),
                window: None,
            },
            before.model.clone(),
        ),
        record(
            EngineCall::Act {
                app: app.clone(),
                target: Target::Id { id: NodeId(10) },
                action: crate::EngineAction::Type { text: "x".into() },
            },
            outcome(if focused { 13 } else { 10 }),
        ),
        record(
            EngineCall::Observe {
                app: app.clone(),
                window: None,
                since: Some(7),
            },
            after,
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.record_view(&before.model);
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Type {
        target: None,
        text: "x".into(),
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap();
    (reply.text().unwrap().into_owned(), engine)
}

#[test]
fn targetless_type_falls_back_to_the_window_and_names_a_readback_focus() {
    let (text, engine) = fallback_type(true);
    assert!(
        text.starts_with("ok type in [e1 textbox Email]\n"),
        "{text}"
    );
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn targetless_type_without_a_readback_focus_prints_a_bare_receipt() {
    let (text, engine) = fallback_type(false);
    assert!(text.starts_with("ok type\n"), "{text}");
    assert!(!text.contains("ok type in"), "{text}");
    assert_eq!(engine.remaining(), 0);
}
