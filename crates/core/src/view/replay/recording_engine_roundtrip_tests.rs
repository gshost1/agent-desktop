use super::RecordingEngine;
use crate::contract::action_outcome::ActionOutcome;
use crate::contract::app_id::AppId;
use crate::contract::app_model::AppModel;
use crate::contract::changes_since::ChangesSince;
use crate::contract::delivery::Delivery;
use crate::contract::engine::Engine;
use crate::contract::engine_action::EngineAction;
use crate::contract::engine_error::EngineError;
use crate::contract::engine_locator::EngineLocator;
use crate::contract::node_id::NodeId;
use crate::contract::observation::Observation;
use crate::contract::search_hit::SearchHit;
use crate::contract::target::Target;
use crate::contract::wait_condition::WaitCondition;
use crate::contract::wait_outcome::WaitOutcome;
use crate::contract::window_kind::WindowKind;
use crate::contract::window_summary::WindowSummary;
use crate::view::replay::recording::Recording;
use crate::view::replay::replay_engine::ReplayEngine;
use crate::view::replay::replay_test_support::{app, click, deadline, model, outcome};
use crate::{Deadline, ReadOut, SearchOut, Truncation};

struct EchoEngine;

fn window(id: u64) -> WindowSummary {
    WindowSummary {
        id: NodeId(id),
        kind: WindowKind::Sheet,
        title: format!("window {id}"),
        on_screen: true,
        focused: false,
    }
}

impl Engine for EchoEngine {
    fn apps(&self, _deadline: &Deadline) -> Result<Vec<AppId>, EngineError> {
        Ok(vec![app()])
    }

    fn windows(
        &self,
        _app: &AppId,
        _deadline: &Deadline,
    ) -> Result<Vec<WindowSummary>, EngineError> {
        Ok(vec![window(3), window(4)])
    }

    fn model(
        &self,
        _app: &AppId,
        window: Option<NodeId>,
        _deadline: &Deadline,
    ) -> Result<AppModel, EngineError> {
        Ok(model(window.map_or(1, |id| id.0)))
    }

    fn observe(
        &self,
        _app: &AppId,
        _window: Option<NodeId>,
        since: Option<u64>,
        _deadline: &Deadline,
    ) -> Result<Observation, EngineError> {
        Ok(Observation {
            model: model(since.unwrap_or(0) + 1),
            changes: since.map(|_| ChangesSince::Gone),
        })
    }

    fn changes_since(
        &self,
        _app: &AppId,
        version: u64,
        _deadline: &Deadline,
    ) -> Result<ChangesSince, EngineError> {
        let _ = version;
        Ok(ChangesSince::Gone)
    }

    fn locate(
        &self,
        _app: &AppId,
        _locator: &EngineLocator,
        _deadline: &Deadline,
    ) -> Result<Vec<NodeId>, EngineError> {
        Ok(vec![NodeId(5), NodeId(6)])
    }

    fn act(
        &self,
        _app: &AppId,
        _target: &Target,
        _action: &EngineAction,
        _deadline: &Deadline,
    ) -> Result<ActionOutcome, EngineError> {
        Ok(outcome())
    }

    fn search(
        &self,
        _app: &AppId,
        text: &str,
        _role: Option<&str>,
        _deadline: &Deadline,
    ) -> Result<SearchOut, EngineError> {
        Ok(SearchOut {
            hits: vec![SearchHit {
                id: Some(NodeId(9)),
                text: text.to_string(),
                visible: false,
                path: vec![NodeId(2)],
                expander: Some(NodeId(8)),
            }],
            truncated: Some(Truncation {
                nodes_read: 3,
                reason: "core_graphics_window_inventory_stalled".to_string(),
            }),
        })
    }

    fn read(
        &self,
        _app: &AppId,
        scope: Option<NodeId>,
        _deadline: &Deadline,
    ) -> Result<ReadOut, EngineError> {
        Ok(ReadOut {
            text: format!("text of {scope:?}"),
            truncated: None,
        })
    }

    fn screenshot(
        &self,
        _app: &AppId,
        _node: Option<NodeId>,
        _deadline: &Deadline,
    ) -> Result<Vec<u8>, EngineError> {
        Ok(vec![137, 80, 78, 71])
    }

    fn launch(&self, _name: &str, _deadline: &Deadline) -> Result<AppId, EngineError> {
        Ok(app())
    }

    fn quit(&self, _app: &AppId, _deadline: &Deadline) -> Result<Delivery, EngineError> {
        Ok(Delivery::Delivered)
    }

    fn focus(
        &self,
        _app: &AppId,
        window: NodeId,
        _deadline: &Deadline,
    ) -> Result<Delivery, EngineError> {
        Ok(Delivery::Verified {
            signal: format!("window {} focused", window.0),
        })
    }

    fn wait(
        &self,
        _app: &AppId,
        _condition: &WaitCondition,
        _deadline: &Deadline,
    ) -> Result<WaitOutcome, EngineError> {
        Ok(WaitOutcome {
            met: true,
            version: 6,
            elapsed_ms: 0,
            changes: crate::ChangeSet {
                from: 4,
                to: 6,
                records: Vec::new(),
                churn: Vec::new(),
                overflow: true,
            },
            model: None,
        })
    }
}

fn menu_target() -> Target {
    Target::Locate {
        locator: EngineLocator::MenuPath {
            segments: vec!["File".into(), "Export".into()],
        },
    }
}

fn named_target() -> Target {
    Target::Locate {
        locator: EngineLocator::Match {
            name: Some("Save".into()),
            role: Some("button".into()),
            text: None,
            within: Some(crate::Anchor::Id { id: NodeId(2) }),
            nth: Some(2),
            after: None,
        },
    }
}

fn named_locator() -> EngineLocator {
    EngineLocator::Match {
        name: Some("Edit".into()),
        role: None,
        text: None,
        within: None,
        nth: None,
        after: Some(crate::Anchor::Text {
            text: "Order 4411".into(),
        }),
    }
}

fn wait_condition() -> WaitCondition {
    WaitCondition::Window {
        title: Some("Save".into()),
        kind: Some(WindowKind::Sheet),
    }
}

#[test]
fn every_engine_method_replays_what_was_recorded_with_its_arguments() {
    let recorder = RecordingEngine::new(EchoEngine);
    let d = deadline();
    let live = vec![
        format!("{:?}", recorder.apps(&d)),
        format!("{:?}", recorder.windows(&app(), &d)),
        format!("{:?}", recorder.model(&app(), Some(NodeId(3)), &d)),
        format!(
            "{:?}",
            recorder.observe(&app(), Some(NodeId(3)), Some(4), &d)
        ),
        format!("{:?}", recorder.changes_since(&app(), 4, &d)),
        format!("{:?}", recorder.locate(&app(), &named_locator(), &d)),
        format!("{:?}", recorder.act(&app(), &menu_target(), &click(), &d)),
        format!("{:?}", recorder.act(&app(), &named_target(), &click(), &d)),
        format!("{:?}", recorder.search(&app(), "Total", Some("cell"), &d)),
        format!("{:?}", recorder.read(&app(), Some(NodeId(2)), &d)),
        format!("{:?}", recorder.screenshot(&app(), Some(NodeId(9)), &d)),
        format!("{:?}", recorder.launch("TextEdit", &d)),
        format!("{:?}", recorder.quit(&app(), &d)),
        format!("{:?}", recorder.focus(&app(), NodeId(4), &d)),
        format!("{:?}", recorder.wait(&app(), &wait_condition(), &d)),
    ];
    let text = recorder.recording().to_json().expect("json");
    let replay = ReplayEngine::new(Recording::from_json(&text).expect("parse"));
    let replayed = vec![
        format!("{:?}", replay.apps(&d)),
        format!("{:?}", replay.windows(&app(), &d)),
        format!("{:?}", replay.model(&app(), Some(NodeId(3)), &d)),
        format!("{:?}", replay.observe(&app(), Some(NodeId(3)), Some(4), &d)),
        format!("{:?}", replay.changes_since(&app(), 4, &d)),
        format!("{:?}", replay.locate(&app(), &named_locator(), &d)),
        format!("{:?}", replay.act(&app(), &menu_target(), &click(), &d)),
        format!("{:?}", replay.act(&app(), &named_target(), &click(), &d)),
        format!("{:?}", replay.search(&app(), "Total", Some("cell"), &d)),
        format!("{:?}", replay.read(&app(), Some(NodeId(2)), &d)),
        format!("{:?}", replay.screenshot(&app(), Some(NodeId(9)), &d)),
        format!("{:?}", replay.launch("TextEdit", &d)),
        format!("{:?}", replay.quit(&app(), &d)),
        format!("{:?}", replay.focus(&app(), NodeId(4), &d)),
        format!("{:?}", replay.wait(&app(), &wait_condition(), &d)),
    ];
    assert_eq!(replayed, live);
    assert_eq!(replay.remaining(), 0);
}

#[test]
fn a_replayed_call_with_one_argument_changed_is_a_mismatch() {
    let recorder = RecordingEngine::new(EchoEngine);
    let d = deadline();
    let _ = recorder.observe(&app(), Some(NodeId(3)), Some(4), &d);
    let replay = ReplayEngine::new(recorder.recording());
    let err = replay
        .observe(&app(), Some(NodeId(3)), None, &d)
        .expect_err("since differs");
    assert!(
        err.message.contains("replay mismatch at call 1"),
        "{}",
        err.message
    );
}
