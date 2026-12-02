use crate::wait::deadline::{VirtualClock, sleep};
use crate::{
    ActionOutcome, AppId, ChangeSet, Deadline, Delivery, Engine, EngineAction, EngineError,
    MemorySessionState, NodeId, Readback, RoleWord, SessionState, Settle, Target,
};
use std::sync::Mutex;
use std::time::Duration;

use super::super::test_support::{app, control, observation};
use super::super::{context::VerbContext, verb::Verb};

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
