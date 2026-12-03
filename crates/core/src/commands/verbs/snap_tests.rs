use crate::wait::deadline::{VirtualClock, sleep};
use crate::{
    AppId, Deadline, Engine, EngineError, EngineLocator, Item, MemorySessionState, NodeId,
    Observation, RefOwner, RoleWord, SessionState,
};
use std::sync::Mutex;
use std::time::Duration;

use super::super::{
    context::VerbContext, snap_options::SnapOptions, target_spec::TargetSpec, test_support::*,
    verb::Verb,
};

#[test]
fn snap_refuses_a_root_ref_whose_control_is_absent_or_hidden() {
    let app = app(1, "Editor");
    let Item::Control(mut hidden) = control(12, "Hidden", RoleWord::Button) else {
        panic!()
    };
    hidden.state.visible = false;
    for items in [vec![], vec![Item::Control(hidden)]] {
        let engine = replay(vec![observed(&app, Some(NodeId(12)), items)]);
        let mut session = MemorySessionState::new();
        session.set_current_app(&app);
        let number = session.number(&RefOwner {
            app: app.clone(),
            id: NodeId(12),
        });
        let result = Verb::Snap(SnapOptions {
            root: Some(TargetSpec::Ref(number.to_string())),
            ..SnapOptions::default()
        })
        .execute(&mut context(
            &engine,
            &mut session,
            &Deadline::standard().unwrap(),
        ));
        assert_eq!(engine.remaining(), 0);
        let error = result.unwrap_err();
        assert_eq!(error.code, "stale_ref");
        assert_eq!(error.message, "Target is no longer available");
    }
}

struct SlowObserveEngine {
    observation: Observation,
    root: NodeId,
    budgets: Mutex<Vec<(&'static str, u64)>>,
    observe_overrun: Duration,
}

impl Engine for SlowObserveEngine {
    fn observe(
        &self,
        _app: &AppId,
        _window: Option<NodeId>,
        _since: Option<u64>,
        deadline: &Deadline,
    ) -> Result<Observation, EngineError> {
        let remaining = deadline.remaining_ms();
        self.budgets.lock().unwrap().push(("observe", remaining));
        sleep(Duration::from_millis(remaining) + self.observe_overrun);
        Ok(self.observation.clone())
    }

    fn locate(
        &self,
        _app: &AppId,
        _locator: &EngineLocator,
        deadline: &Deadline,
    ) -> Result<Vec<NodeId>, EngineError> {
        let remaining = deadline.remaining_ms();
        self.budgets.lock().unwrap().push(("locate", remaining));
        sleep(Duration::from_millis(remaining));
        Ok(vec![self.root])
    }

    fn screenshot(
        &self,
        _app: &AppId,
        _node: Option<NodeId>,
        deadline: &Deadline,
    ) -> Result<Vec<u8>, EngineError> {
        let remaining = deadline.remaining_ms();
        self.budgets.lock().unwrap().push(("screenshot", remaining));
        if remaining == 0 {
            return Err(deadline.timeout_error().into());
        }
        Ok(vec![137, 80, 78, 71])
    }
}

#[test]
fn snap_root_locator_reserves_budget_for_locate_and_observe() {
    let _clock = VirtualClock::freeze();
    let app = app(1, "Editor");
    let observation = observation(&app, vec![control(12, "Primary", RoleWord::Button)]);
    let engine = SlowObserveEngine {
        observation,
        root: NodeId(12),
        budgets: Mutex::new(vec![]),
        observe_overrun: Duration::ZERO,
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

    Verb::Snap(SnapOptions {
        root: Some(TargetSpec::Name {
            name: "Primary".into(),
            role: None,
            qualifier: None,
        }),
        ..SnapOptions::default()
    })
    .execute(&mut ctx)
    .unwrap();

    let budgets = engine.budgets.lock().unwrap();
    assert_eq!(budgets.len(), 2);
    assert_eq!(budgets[0], ("locate", 5_000));
    assert_eq!(budgets[1].0, "observe");
    assert!(budgets[1].1 <= 10_000, "observe budget: {}", budgets[1].1);
}

#[test]
fn snap_root_locator_leaves_the_png_reserve() {
    let _clock = VirtualClock::freeze();
    let app = app(1, "Editor");
    let observation = observation(&app, vec![control(12, "Primary", RoleWord::Button)]);
    let engine = SlowObserveEngine {
        observation,
        root: NodeId(12),
        budgets: Mutex::new(vec![]),
        observe_overrun: Duration::ZERO,
    };
    let mut session = MemorySessionState::new();
    session.set_current_app(&app);
    let deadline = Deadline::after(15_000).unwrap();
    let png = std::env::temp_dir().join(format!(
        "agent-desktop-snap-test-{}-{}.png",
        std::process::id(),
        15_000
    ));
    let mut ctx = VerbContext {
        engine: &engine,
        session: &mut session,
        deadline: &deadline,
        app: None,
    };

    Verb::Snap(SnapOptions {
        root: Some(TargetSpec::Name {
            name: "Primary".into(),
            role: None,
            qualifier: None,
        }),
        png: Some(png.clone()),
        ..SnapOptions::default()
    })
    .execute(&mut ctx)
    .unwrap();

    let budgets = engine.budgets.lock().unwrap();
    assert_eq!(budgets.len(), 3);
    assert_eq!(budgets[0], ("locate", 5_000));
    assert_eq!(budgets[1].0, "observe");
    assert!(budgets[1].1 <= 8_500, "observe budget: {}", budgets[1].1);
    assert_eq!(budgets[2].0, "screenshot");
    assert!(budgets[2].1 >= 1_400, "screenshot budget: {}", budgets[2].1);
    drop(budgets);
    let _ = std::fs::remove_file(png);
}

#[test]
fn snap_root_locator_cannot_spend_the_png_reserve_when_observe_finishes_late() {
    let _clock = VirtualClock::freeze();
    let app = app(1, "Editor");
    let observation = observation(&app, vec![control(12, "Primary", RoleWord::Button)]);
    let engine = SlowObserveEngine {
        observation,
        root: NodeId(12),
        budgets: Mutex::new(vec![]),
        observe_overrun: Duration::from_millis(500),
    };
    let mut session = MemorySessionState::new();
    session.set_current_app(&app);
    let deadline = Deadline::after(15_000).unwrap();
    let png = std::env::temp_dir().join(format!(
        "agent-desktop-snap-late-{}.png",
        std::process::id()
    ));
    let mut ctx = VerbContext {
        engine: &engine,
        session: &mut session,
        deadline: &deadline,
        app: None,
    };

    Verb::Snap(SnapOptions {
        root: Some(TargetSpec::Name {
            name: "Primary".into(),
            role: None,
            qualifier: None,
        }),
        png: Some(png.clone()),
        ..SnapOptions::default()
    })
    .execute(&mut ctx)
    .unwrap();

    let budgets = engine.budgets.lock().unwrap();
    assert_eq!(budgets.len(), 3);
    assert_eq!(budgets[0], ("locate", 5_000));
    assert_eq!(budgets[1], ("observe", 8_500));
    assert_eq!(budgets[2], ("screenshot", 1_000));
    drop(budgets);
    let _ = std::fs::remove_file(png);
}
