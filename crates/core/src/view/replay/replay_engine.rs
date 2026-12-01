use std::sync::Mutex;

use serde::de::DeserializeOwned;

use super::engine_call::EngineCall;
use super::recorded_call::RecordedCall;
use super::recorded_result::RecordedResult;
use super::recording::Recording;
use super::replay_failure;
use crate::Deadline;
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
use crate::contract::read_out::ReadOut;
use crate::contract::search_out::SearchOut;
use crate::contract::target::Target;
use crate::contract::wait_condition::WaitCondition;
use crate::contract::wait_outcome::WaitOutcome;
use crate::contract::window_summary::WindowSummary;

/// Answers `Engine` calls from a recording, in order. A call that differs from the recorded one, or one past the
/// end, fails with `internal` and does not advance, so a test sees exactly where the surface diverged. A matching
/// call whose recorded result does not fit its type, or could not be recorded, also fails but does advance: the
/// call itself was the expected one.
pub struct ReplayEngine {
    calls: Vec<RecordedCall>,
    next: Mutex<usize>,
}

impl ReplayEngine {
    pub fn new(recording: Recording) -> Self {
        Self {
            calls: recording.calls,
            next: Mutex::new(0),
        }
    }

    /// Recorded calls not yet answered; a finished replay test expects zero.
    pub fn remaining(&self) -> usize {
        let next = *self
            .next
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.calls.len().saturating_sub(next)
    }

    fn answer<T: DeserializeOwned>(&self, call: EngineCall) -> Result<T, EngineError> {
        let mut next = self
            .next
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let position = *next + 1;
        let recorded = self.calls.get(*next).ok_or_else(|| {
            replay_failure(format!(
                "replay ran out: call {position} ({}) was not recorded",
                call.method()
            ))
        })?;
        let expected = to_json(&recorded.call)?;
        let actual = to_json(&call)?;
        if expected != actual {
            return Err(replay_failure(format!(
                "replay mismatch at call {position}: recorded {expected}, got {actual}"
            )));
        }
        *next += 1;
        match &recorded.result {
            RecordedResult::Ok { value } => serde_json::from_value(value.clone()).map_err(|err| {
                replay_failure(format!(
                    "recorded result of call {position} ({}) does not fit its type: {err}",
                    call.method()
                ))
            }),
            RecordedResult::Err { error } => Err(error.clone()),
            RecordedResult::Unrecordable { reason } => Err(replay_failure(format!(
                "call {position} ({}) returned a result that could not be recorded: {reason}",
                call.method()
            ))),
        }
    }
}

fn to_json(call: &EngineCall) -> Result<serde_json::Value, EngineError> {
    serde_json::to_value(call)
        .map_err(|err| replay_failure(format!("engine call did not serialize: {err}")))
}

impl Engine for ReplayEngine {
    fn apps(&self, _deadline: &Deadline) -> Result<Vec<AppId>, EngineError> {
        self.answer(EngineCall::Apps)
    }

    fn windows(
        &self,
        app: &AppId,
        _deadline: &Deadline,
    ) -> Result<Vec<WindowSummary>, EngineError> {
        self.answer(EngineCall::Windows { app: app.clone() })
    }

    fn model(
        &self,
        app: &AppId,
        window: Option<NodeId>,
        _deadline: &Deadline,
    ) -> Result<AppModel, EngineError> {
        self.answer(EngineCall::Model {
            app: app.clone(),
            window,
        })
    }

    fn observe(
        &self,
        app: &AppId,
        window: Option<NodeId>,
        since: Option<u64>,
        _deadline: &Deadline,
    ) -> Result<Observation, EngineError> {
        self.answer(EngineCall::Observe {
            app: app.clone(),
            window,
            since,
        })
    }

    fn changes_since(
        &self,
        app: &AppId,
        version: u64,
        _deadline: &Deadline,
    ) -> Result<ChangesSince, EngineError> {
        self.answer(EngineCall::ChangesSince {
            app: app.clone(),
            version,
        })
    }

    fn locate(
        &self,
        app: &AppId,
        locator: &EngineLocator,
        _deadline: &Deadline,
    ) -> Result<Vec<NodeId>, EngineError> {
        self.answer(EngineCall::Locate {
            app: app.clone(),
            locator: locator.clone(),
        })
    }

    fn act(
        &self,
        app: &AppId,
        target: &Target,
        action: &EngineAction,
        _deadline: &Deadline,
    ) -> Result<ActionOutcome, EngineError> {
        self.answer(EngineCall::Act {
            app: app.clone(),
            target: target.clone(),
            action: action.clone(),
        })
    }

    fn search(
        &self,
        app: &AppId,
        text: &str,
        role: Option<&str>,
        _deadline: &Deadline,
    ) -> Result<SearchOut, EngineError> {
        self.answer(EngineCall::Search {
            app: app.clone(),
            text: text.to_string(),
            role: role.map(str::to_string),
        })
    }

    fn read(
        &self,
        app: &AppId,
        scope: Option<NodeId>,
        _deadline: &Deadline,
    ) -> Result<ReadOut, EngineError> {
        self.answer(EngineCall::Read {
            app: app.clone(),
            scope,
        })
    }

    fn screenshot(
        &self,
        app: &AppId,
        node: Option<NodeId>,
        _deadline: &Deadline,
    ) -> Result<Vec<u8>, EngineError> {
        self.answer(EngineCall::Screenshot {
            app: app.clone(),
            node,
        })
    }

    fn launch(&self, name: &str, _deadline: &Deadline) -> Result<AppId, EngineError> {
        self.answer(EngineCall::Launch {
            name: name.to_string(),
        })
    }

    fn quit(&self, app: &AppId, _deadline: &Deadline) -> Result<Delivery, EngineError> {
        self.answer(EngineCall::Quit { app: app.clone() })
    }

    fn focus(
        &self,
        app: &AppId,
        window: NodeId,
        _deadline: &Deadline,
    ) -> Result<Delivery, EngineError> {
        self.answer(EngineCall::Focus {
            app: app.clone(),
            window,
        })
    }

    fn wait(
        &self,
        app: &AppId,
        condition: &WaitCondition,
        _deadline: &Deadline,
    ) -> Result<WaitOutcome, EngineError> {
        self.answer(EngineCall::Wait {
            app: app.clone(),
            condition: condition.clone(),
        })
    }
}

#[cfg(test)]
#[path = "replay_engine_tests.rs"]
mod tests;
