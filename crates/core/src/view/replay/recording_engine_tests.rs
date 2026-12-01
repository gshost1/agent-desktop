use super::RecordingEngine;
use crate::Deadline;
use crate::contract::action_outcome::ActionOutcome;
use crate::contract::app_id::AppId;
use crate::contract::app_model::AppModel;
use crate::contract::engine::Engine;
use crate::contract::engine_action::EngineAction;
use crate::contract::engine_error::EngineError;
use crate::contract::node_id::NodeId;
use crate::contract::refusal_code::RefusalCode;
use crate::contract::target::Target;
use crate::view::replay::recording::Recording;
use crate::view::replay::replay_engine::ReplayEngine;
use crate::view::replay::replay_engine::tests::{app, click, model, outcome};

struct ScriptedEngine;

impl Engine for ScriptedEngine {
    fn model(
        &self,
        _app: &AppId,
        _window: Option<NodeId>,
        _deadline: &Deadline,
    ) -> Result<AppModel, EngineError> {
        Ok(model(3))
    }

    fn act(
        &self,
        _app: &AppId,
        target: &Target,
        _action: &EngineAction,
        _deadline: &Deadline,
    ) -> Result<ActionOutcome, EngineError> {
        match target {
            Target::Id { id } if *id == NodeId(7) => Ok(outcome()),
            _ => Err(EngineError {
                code: RefusalCode::StaleRef,
                message: "element is gone".into(),
                details: None,
                candidates: vec![],
            }),
        }
    }
}

fn deadline() -> Deadline {
    Deadline::after(5_000).expect("deadline")
}

#[test]
fn a_recording_replays_to_the_same_results() {
    let recorder = RecordingEngine::new(ScriptedEngine);
    let live_model = recorder.model(&app(), None, &deadline()).expect("model");
    let hit = Target::Id { id: NodeId(7) };
    let miss = Target::Id { id: NodeId(9) };
    let live_outcome = recorder
        .act(&app(), &hit, &click(), &deadline())
        .expect("act");
    let live_error = recorder
        .act(&app(), &miss, &click(), &deadline())
        .expect_err("stale");
    let live_apps = recorder.apps(&deadline()).expect_err("not supported");

    let text = recorder.recording().to_json().expect("json");
    let replay = ReplayEngine::new(Recording::from_json(&text).expect("parse"));

    assert_eq!(
        replay.model(&app(), None, &deadline()).expect("model"),
        live_model
    );
    assert_eq!(
        replay
            .act(&app(), &hit, &click(), &deadline())
            .expect("act"),
        live_outcome
    );
    let replayed_error = replay
        .act(&app(), &miss, &click(), &deadline())
        .expect_err("stale");
    assert_eq!(replayed_error, live_error);
    let replayed_apps = replay.apps(&deadline()).expect_err("not supported");
    assert_eq!(replayed_apps, live_apps);
    assert_eq!(replay.remaining(), 0);
}

#[test]
fn the_recording_holds_one_entry_per_call_in_order() {
    let recorder = RecordingEngine::new(ScriptedEngine);
    let _ = recorder.model(&app(), None, &deadline());
    let _ = recorder.apps(&deadline());
    let methods: Vec<&str> = recorder
        .recording()
        .calls
        .iter()
        .map(|recorded| recorded.call.method())
        .collect();
    assert_eq!(methods, ["model", "apps"]);
}
