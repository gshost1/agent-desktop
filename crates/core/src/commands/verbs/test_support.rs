use serde::Serialize;
use serde_json::to_value;

use crate::{
    ActionOutcome, AppId, AppModel, Block, BlockKind, ChangeSet, Control, ControlState, Deadline,
    Delivery, EngineAction, EngineCall, Item, MemorySessionState, NodeId, Observation, Readback,
    RecordedCall, RecordedResult, Recording, ReplayEngine, RoleWord, SearchHit, SearchOut, Settle,
    StableKey, Target, Truncation, WindowKind, WindowModel, WindowSummary,
};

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
    engine: &'a ReplayEngine,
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
            readback,
        },
    )
}
