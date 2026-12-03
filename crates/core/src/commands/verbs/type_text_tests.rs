use crate::wait::deadline::{VirtualClock, sleep};
use crate::{
    ActionOutcome, AppId, ChangeSet, ChangesSince, Deadline, Delivery, Engine, EngineAction,
    EngineCall, EngineError, MemorySessionState, NodeId, Readback, RoleWord, SessionState, Settle,
    Target,
};
use std::sync::Mutex;
use std::time::Duration;

use super::super::context::VerbContext;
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
        model: None,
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

struct SlowFocusEngine {
    model: crate::AppModel,
    outcome: ActionOutcome,
    budgets: Mutex<Vec<(&'static str, u64)>>,
}

impl Engine for SlowFocusEngine {
    fn model(
        &self,
        _app: &AppId,
        _window: Option<NodeId>,
        deadline: &Deadline,
    ) -> Result<crate::AppModel, EngineError> {
        let remaining = deadline.remaining_ms();
        self.budgets.lock().unwrap().push(("model", remaining));
        sleep(Duration::from_millis(remaining));
        Ok(self.model.clone())
    }

    fn act(
        &self,
        _app: &AppId,
        _target: &Target,
        _action: &EngineAction,
        deadline: &Deadline,
    ) -> Result<ActionOutcome, EngineError> {
        self.budgets
            .lock()
            .unwrap()
            .push(("act", deadline.remaining_ms()));
        Ok(self.outcome.clone())
    }
}

#[test]
fn type_without_a_target_reserves_most_of_the_deadline_for_the_action() {
    let _clock = VirtualClock::freeze();
    let app = app(1, "Editor");
    let model = observation(&app, vec![control(12, "Editor", RoleWord::Textbox)]).model;
    let outcome = ActionOutcome {
        target: NodeId(12),
        delivery: Delivery::Delivered,
        settle: Settle::Quiet { ms: 1 },
        changes: ChangeSet {
            from: 6,
            to: 7,
            records: vec![],
            churn: vec![],
            overflow: false,
        },
        model: None,
        readback: Some(Readback::Value { value: "hi".into() }),
    };
    let engine = SlowFocusEngine {
        model,
        outcome,
        budgets: Mutex::new(vec![]),
    };
    let mut session = MemorySessionState::new();
    session.set_current_app(&app);
    let deadline = Deadline::after(15_000).unwrap();
    let mut ctx = VerbContext {
        engine: &engine,
        session: &mut session,
        deadline: &deadline,
        app: None,
    };

    Verb::Type {
        target: None,
        text: "hi".into(),
    }
    .execute(&mut ctx)
    .unwrap();

    let budgets = engine.budgets.lock().unwrap();
    assert_eq!(budgets.len(), 2);
    assert_eq!(budgets[0], ("model", 3_000));
    assert_eq!(budgets[1], ("act", 12_000));
}

#[test]
fn targetless_type_with_a_carried_outcome_model_observes_nothing_afterward() {
    let app = app(1, "Editor");
    let mut before = observation(&app, vec![control(12, "Email", RoleWord::Textbox)]).model;
    before.version = 7;
    before.focused = Some(NodeId(12));
    let mut after = before.clone();
    after.version = 8;
    let engine = counting_engine(&before, &after);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.record_view(&before);
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Type {
        target: None,
        text: "x".into(),
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap();

    assert!(
        reply
            .text()
            .unwrap()
            .starts_with("ok type in [e1 textbox Email]\n")
    );
    assert_eq!(engine.read_counts(), (1, 0));
    assert_eq!(state.cursor(&app), Some(8));
    assert_eq!(state.model(&app, 8), Some(after));
}
