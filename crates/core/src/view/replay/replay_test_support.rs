//! Builders shared by the replay tests.

use crate::Deadline;
use crate::contract::action_outcome::ActionOutcome;
use crate::contract::app_id::AppId;
use crate::contract::app_model::AppModel;
use crate::contract::block::Block;
use crate::contract::block_kind::BlockKind;
use crate::contract::change_set::ChangeSet;
use crate::contract::delivery::Delivery;
use crate::contract::engine_action::EngineAction;
use crate::contract::node_id::NodeId;
use crate::contract::pointer_button::PointerButton;
use crate::contract::settle::Settle;
use crate::contract::window_kind::WindowKind;
use crate::contract::window_model::WindowModel;
use crate::view::replay::engine_call::EngineCall;
use crate::view::replay::recorded_call::RecordedCall;
use crate::view::replay::recorded_result::RecordedResult;

pub(crate) fn app() -> AppId {
    AppId {
        pid: 42,
        bundle_id: Some("com.example".into()),
        name: "Example".into(),
        started_ms: 1_764_547_200_000,
    }
}

pub(crate) fn model(version: u64) -> AppModel {
    AppModel {
        app: app(),
        version,
        windows: vec![WindowModel {
            id: NodeId(1),
            kind: WindowKind::Window,
            title: "Untitled".into(),
            on_screen: true,
            body: Block {
                id: NodeId(2),
                kind: BlockKind::Group,
                label: None,
                items: vec![],
                rows_below: None,
            },
        }],
        menubar: None,
        focused: None,
        truncated: None,
    }
}

pub(crate) fn click() -> EngineAction {
    EngineAction::Click {
        count: 1,
        button: PointerButton::Left,
    }
}

pub(crate) fn outcome() -> ActionOutcome {
    ActionOutcome {
        target: NodeId(7),
        delivery: Delivery::Verified {
            signal: "window_closed".into(),
        },
        settle: Settle::Quiet { ms: 250 },
        changes: ChangeSet {
            from: 3,
            to: 4,
            records: vec![],
            churn: vec![],
            overflow: false,
        },
        model: None,
        readback: None,
    }
}

pub(crate) fn ok_call<T: serde::Serialize>(call: EngineCall, value: &T) -> RecordedCall {
    RecordedCall {
        call,
        result: RecordedResult::Ok {
            value: serde_json::to_value(value).expect("test value serializes"),
        },
    }
}

pub(crate) fn deadline() -> Deadline {
    Deadline::after(5_000).expect("deadline")
}
