use super::ReplayEngine;
use crate::contract::engine::Engine;
use crate::contract::engine_error::EngineError;
use crate::contract::node_id::NodeId;
use crate::contract::refusal_code::RefusalCode;
use crate::contract::target::Target;
use crate::view::replay::engine_call::EngineCall;
use crate::view::replay::recorded_call::RecordedCall;
use crate::view::replay::recorded_result::RecordedResult;
use crate::view::replay::recording::Recording;
use crate::view::replay::replay_test_support::{app, click, deadline, model, ok_call, outcome};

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
fn a_recording_from_another_contract_version_is_refused_before_its_calls_are_read() {
    let text = serde_json::json!({
        "contract_version": crate::contract::CONTRACT_VERSION + 1,
        "calls": [{"call": {"method": "a_method_from_the_future"}, "result": "ok", "value": 1}]
    })
    .to_string();
    let err = Recording::from_json(&text).expect_err("version");
    assert!(
        err.message.contains("this build speaks contract"),
        "{}",
        err.message
    );
    let unversioned = Recording::from_json(r#"{"calls": []}"#).expect_err("no version");
    assert!(
        unversioned.message.contains("made under no contract"),
        "{}",
        unversioned.message
    );
}

#[test]
fn an_unrecordable_result_fails_on_replay_and_names_the_call() {
    let engine = ReplayEngine::new(Recording::new(vec![RecordedCall {
        call: EngineCall::Apps,
        result: RecordedResult::Unrecordable {
            reason: "value too large".into(),
        },
    }]));
    let err = engine.apps(&deadline()).expect_err("unrecordable");
    assert_eq!(err.code, RefusalCode::Internal);
    assert!(
        err.message.contains(
            "call 1 (apps) returned a result that could not be recorded: value too large"
        ),
        "{}",
        err.message
    );
    assert_eq!(engine.remaining(), 0);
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
