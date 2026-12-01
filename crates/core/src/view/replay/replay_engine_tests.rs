use super::ReplayEngine;
use crate::Deadline;
use crate::contract::action_outcome::ActionOutcome;
use crate::contract::app_id::AppId;
use crate::contract::app_model::AppModel;
use crate::contract::block::Block;
use crate::contract::block_kind::BlockKind;
use crate::contract::change_set::ChangeSet;
use crate::contract::delivery::Delivery;
use crate::contract::engine::Engine;
use crate::contract::engine_action::EngineAction;
use crate::contract::engine_error::EngineError;
use crate::contract::node_id::NodeId;
use crate::contract::pointer_button::PointerButton;
use crate::contract::refusal_code::RefusalCode;
use crate::contract::settle::Settle;
use crate::contract::target::Target;
use crate::contract::window_kind::WindowKind;
use crate::contract::window_model::WindowModel;
use crate::view::replay::engine_call::EngineCall;
use crate::view::replay::recorded_call::RecordedCall;
use crate::view::replay::recorded_result::RecordedResult;
use crate::view::replay::recording::Recording;

pub(crate) fn app() -> AppId {
    AppId {
        pid: 42,
        bundle_id: Some("com.example".into()),
        name: "Example".into(),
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
        readback: None,
    }
}

fn ok_call<T: serde::Serialize>(call: EngineCall, value: &T) -> RecordedCall {
    RecordedCall {
        call,
        result: RecordedResult::Ok {
            value: serde_json::to_value(value).expect("test value serializes"),
        },
    }
}

fn deadline() -> Deadline {
    Deadline::after(5_000).expect("deadline")
}

fn model_call() -> EngineCall {
    EngineCall::Model {
        app: app(),
        window: None,
    }
}

fn act_call(id: u64) -> EngineCall {
    EngineCall::Act {
        app: app(),
        target: Target::Id { id: NodeId(id) },
        action: click(),
    }
}

#[test]
fn replays_recorded_values_in_order() {
    let engine = ReplayEngine::new(Recording::new(vec![
        ok_call(model_call(), &model(3)),
        ok_call(act_call(7), &outcome()),
    ]));
    assert_eq!(
        engine.model(&app(), None, &deadline()).expect("model"),
        model(3)
    );
    let target = Target::Id { id: NodeId(7) };
    assert_eq!(
        engine
            .act(&app(), &target, &click(), &deadline())
            .expect("act"),
        outcome()
    );
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn a_different_call_fails_and_does_not_advance() {
    let engine = ReplayEngine::new(Recording::new(vec![ok_call(act_call(7), &outcome())]));
    let wrong = Target::Id { id: NodeId(8) };
    let err = engine
        .act(&app(), &wrong, &click(), &deadline())
        .expect_err("mismatch");
    assert_eq!(err.code, RefusalCode::Internal);
    assert!(
        err.message.contains("replay mismatch at call 1"),
        "{}",
        err.message
    );
    assert_eq!(engine.remaining(), 1);
    let right = Target::Id { id: NodeId(7) };
    assert!(engine.act(&app(), &right, &click(), &deadline()).is_ok());
}

#[test]
fn a_call_past_the_end_fails() {
    let engine = ReplayEngine::new(Recording::new(vec![]));
    let err = engine.apps(&deadline()).expect_err("exhausted");
    assert_eq!(err.code, RefusalCode::Internal);
    assert!(
        err.message.contains("replay ran out: call 1 (apps)"),
        "{}",
        err.message
    );
}

#[test]
fn a_recorded_error_comes_back_with_code_message_and_details() {
    let recorded = EngineError {
        code: RefusalCode::StaleRef,
        message: "e12 is gone".into(),
        details: Some(serde_json::json!({"kind": "element_gone"})),
        candidates: vec![],
    };
    let engine = ReplayEngine::new(Recording::new(vec![RecordedCall {
        call: act_call(12),
        result: RecordedResult::Err {
            error: recorded.clone(),
        },
    }]));
    let target = Target::Id { id: NodeId(12) };
    let err = engine
        .act(&app(), &target, &click(), &deadline())
        .expect_err("recorded error");
    assert_eq!(err, recorded);
}

#[test]
fn a_result_of_the_wrong_shape_names_the_call() {
    let engine = ReplayEngine::new(Recording::new(vec![RecordedCall {
        call: model_call(),
        result: RecordedResult::Ok {
            value: serde_json::json!({"not": "a model"}),
        },
    }]));
    let err = engine
        .model(&app(), None, &deadline())
        .expect_err("bad shape");
    assert!(
        err.message
            .contains("recorded result of call 1 (model) does not fit its type"),
        "{}",
        err.message
    );
}

#[test]
fn a_recording_from_another_contract_version_is_refused() {
    let mut recording = Recording::new(vec![]);
    recording.contract_version += 1;
    let text = recording.to_json().expect("json");
    let err = Recording::from_json(&text).expect_err("version");
    assert!(
        err.message.contains("this build speaks contract"),
        "{}",
        err.message
    );
}

#[test]
fn observe_replays_model_and_changes_from_one_version() {
    let observed = crate::contract::observation::Observation {
        model: model(4),
        changes: Some(crate::contract::changes_since::ChangesSince::Gone),
    };
    let call = EngineCall::Observe {
        app: app(),
        window: None,
        since: Some(3),
    };
    let engine = ReplayEngine::new(Recording::new(vec![ok_call(call, &observed)]));
    assert_eq!(
        engine
            .observe(&app(), None, Some(3), &deadline())
            .expect("observe"),
        observed
    );
    assert_eq!(engine.remaining(), 0);
}
