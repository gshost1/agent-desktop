use serde::Serialize;
use serde_json::to_value;

use crate::{
    ActionOutcome, AppId, AppModel, Block, BlockKind, ChangeSet, Control, ControlState, Deadline,
    Delivery, Engine, EngineAction, EngineCall, EngineError, Item, MemorySessionState, NodeId,
    Observation, Readback, RecordedCall, RecordedResult, Recording, ReplayEngine, RoleWord,
    SearchHit, SearchOut, Settle, StableKey, Target, Truncation, WaitCondition, WaitOutcome,
    WindowKind, WindowModel, WindowSummary,
};
use std::sync::Mutex;

use super::context::VerbContext;

pub(super) fn app(pid: i32, name: &str) -> AppId {
    AppId {
        pid,
        name: name.into(),
        bundle_id: None,
        started_ms: 1_700_000_000_000,
    }
}

pub(super) fn record(call: EngineCall, value: impl Serialize) -> RecordedCall {
    RecordedCall {
        call,
        result: RecordedResult::Ok {
            value: to_value(value).unwrap(),
        },
    }
}

pub(super) fn replay(calls: Vec<RecordedCall>) -> ReplayEngine {
    ReplayEngine::new(Recording::new(calls))
}

pub(super) fn context<'a>(
    engine: &'a dyn Engine,
    state: &'a mut MemorySessionState,
    deadline: &'a Deadline,
) -> VerbContext<'a> {
    VerbContext {
        engine,
        session: state,
        deadline,
        app: None,
    }
}

pub(super) fn control(id: u64, name: &str, role: RoleWord) -> Item {
    Item::Control(Control {
        id: NodeId(id),
        stable: StableKey {
            key: format!("key-{id}"),
            ambiguous: false,
        },
        name: name.into(),
        role,
        value: None,
        state: ControlState {
            states: vec![],
            options: None,
            actions: vec![],
            visible: true,
        },
        rebound: false,
    })
}

pub(super) fn observation(app: &AppId, items: Vec<Item>) -> Observation {
    Observation {
        model: AppModel {
            app: app.clone(),
            version: 7,
            windows: vec![WindowModel {
                id: NodeId(10),
                kind: WindowKind::Window,
                title: "Window".into(),
                on_screen: true,
                body: Block {
                    id: NodeId(11),
                    kind: BlockKind::Group,
                    label: None,
                    items,
                    rows_below: None,
                },
            }],
            menubar: None,
            focused: Some(NodeId(12)),
            truncated: None,
        },
        changes: None,
    }
}

pub(super) fn observed(app: &AppId, window: Option<NodeId>, items: Vec<Item>) -> RecordedCall {
    record(
        EngineCall::Observe {
            app: app.clone(),
            window,
            since: None,
        },
        observation(app, items),
    )
}

pub(super) fn windows(app: &AppId) -> RecordedCall {
    record(
        EngineCall::Windows { app: app.clone() },
        vec![WindowSummary {
            id: NodeId(10),
            kind: WindowKind::Window,
            title: "Window".into(),
            on_screen: true,
            focused: true,
        }],
    )
}

pub(super) fn hit(id: Option<u64>, visible: bool) -> SearchHit {
    SearchHit {
        id: id.map(NodeId),
        text: "Anchor".into(),
        path: vec![],
        expander: None,
        visible,
    }
}

pub(super) fn search(app: &AppId, text: &str, hits: Vec<SearchHit>) -> RecordedCall {
    search_out(
        app,
        text,
        SearchOut {
            hits,
            truncated: None,
        },
    )
}

pub(super) fn truncated_search(
    app: &AppId,
    text: &str,
    hits: Vec<SearchHit>,
    truncated: Truncation,
) -> RecordedCall {
    search_out(
        app,
        text,
        SearchOut {
            hits,
            truncated: Some(truncated),
        },
    )
}

fn search_out(app: &AppId, text: &str, out: SearchOut) -> RecordedCall {
    record(
        EngineCall::Search {
            app: app.clone(),
            text: text.into(),
            role: None,
        },
        out,
    )
}

pub(super) fn action(
    app: &AppId,
    target: Target,
    action: EngineAction,
    to: u64,
    readback: Option<Readback>,
) -> RecordedCall {
    record(
        EngineCall::Act {
            app: app.clone(),
            target,
            action,
        },
        ActionOutcome {
            target: NodeId(12),
            delivery: Delivery::Delivered,
            settle: Settle::Quiet { ms: 1 },
            changes: ChangeSet {
                from: to - 1,
                to,
                records: vec![],
                churn: vec![],
                overflow: false,
            },
            model: None,
            readback,
        },
    )
}

pub(super) struct ReadCountEngine {
    before: AppModel,
    after: AppModel,
    action: ActionOutcome,
    wait: WaitOutcome,
    reads: Mutex<Vec<&'static str>>,
}

impl ReadCountEngine {
    pub(super) fn read_counts(&self) -> (usize, usize) {
        let reads = self.reads.lock().unwrap();
        (
            reads.iter().filter(|call| **call == "model").count(),
            reads.iter().filter(|call| **call == "observe").count(),
        )
    }
}

pub(super) fn counting_engine(before: &AppModel, after: &AppModel) -> ReadCountEngine {
    let changes = ChangeSet {
        from: before.version,
        to: after.version,
        records: vec![],
        churn: vec![],
        overflow: false,
    };
    ReadCountEngine {
        before: before.clone(),
        after: after.clone(),
        action: ActionOutcome {
            target: NodeId(12),
            delivery: Delivery::Delivered,
            settle: Settle::Quiet { ms: 1 },
            changes: changes.clone(),
            model: Some(after.clone()),
            readback: None,
        },
        wait: WaitOutcome {
            met: true,
            version: after.version,
            elapsed_ms: 1,
            changes,
            model: Some(after.clone()),
        },
        reads: Mutex::new(vec![]),
    }
}

pub(super) fn counting_engine_without_models(
    before: &AppModel,
    after: &AppModel,
) -> ReadCountEngine {
    let mut engine = counting_engine(before, after);
    engine.action.model = None;
    engine.wait.model = None;
    engine
}

impl Engine for ReadCountEngine {
    fn model(
        &self,
        _app: &AppId,
        _window: Option<NodeId>,
        _deadline: &Deadline,
    ) -> Result<AppModel, EngineError> {
        self.reads.lock().unwrap().push("model");
        Ok(self.before.clone())
    }

    fn observe(
        &self,
        _app: &AppId,
        _window: Option<NodeId>,
        _since: Option<u64>,
        _deadline: &Deadline,
    ) -> Result<Observation, EngineError> {
        self.reads.lock().unwrap().push("observe");
        Ok(Observation {
            model: self.after.clone(),
            changes: None,
        })
    }

    fn act(
        &self,
        _app: &AppId,
        _target: &Target,
        _action: &EngineAction,
        _deadline: &Deadline,
    ) -> Result<ActionOutcome, EngineError> {
        Ok(self.action.clone())
    }

    fn wait(
        &self,
        _app: &AppId,
        _condition: &WaitCondition,
        _deadline: &Deadline,
    ) -> Result<WaitOutcome, EngineError> {
        Ok(self.wait.clone())
    }
}
