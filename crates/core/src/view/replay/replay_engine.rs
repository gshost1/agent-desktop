use std::sync::Mutex;

use serde::de::DeserializeOwned;

use super::engine_call::EngineCall;
use super::recorded_call::RecordedCall;
use super::recorded_result::RecordedResult;
use super::recording::Recording;
use crate::contract::action_outcome::ActionOutcome;
use crate::contract::app_id::AppId;
use crate::contract::app_model::AppModel;
use crate::contract::changes_since::ChangesSince;
use crate::contract::delivery::Delivery;
use crate::contract::engine::Engine;
use crate::contract::engine_action::EngineAction;
use crate::contract::node_id::NodeId;
use crate::contract::search_hit::SearchHit;
use crate::contract::target::Target;
use crate::contract::wait_condition::WaitCondition;
use crate::contract::wait_outcome::WaitOutcome;
use crate::contract::window_summary::WindowSummary;
use crate::{AdapterError, Deadline};

/// Answers `Engine` calls from a recording, in order. A call that differs from the recorded one, or one past the
/// end, fails with `INTERNAL` and does not advance, so a test sees exactly where the surface diverged.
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

    fn answer<T: DeserializeOwned>(&self, call: EngineCall) -> Result<T, AdapterError> {
        let mut next = self
            .next
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let position = *next + 1;
        let recorded = self.calls.get(*next).ok_or_else(|| {
            AdapterError::internal(format!(
                "replay ran out: call {position} ({}) was not recorded",
                call.method()
            ))
        })?;
        let expected = to_json(&recorded.call)?;
        let actual = to_json(&call)?;
        if expected != actual {
            return Err(AdapterError::internal(format!(
                "replay mismatch at call {position}: recorded {expected}, got {actual}"
            )));
        }
        *next += 1;
        match &recorded.result {
            RecordedResult::Ok { value } => serde_json::from_value(value.clone()).map_err(|err| {
                AdapterError::internal(format!(
                    "recorded result of call {position} ({}) does not fit its type: {err}",
                    call.method()
                ))
            }),
            RecordedResult::Err { error } => Err(error.clone().into()),
        }
    }
}

fn to_json(call: &EngineCall) -> Result<serde_json::Value, AdapterError> {
    serde_json::to_value(call)
        .map_err(|err| AdapterError::internal(format!("engine call did not serialize: {err}")))
}

impl Engine for ReplayEngine {
    fn apps(&self, _deadline: &Deadline) -> Result<Vec<AppId>, AdapterError> {
        self.answer(EngineCall::Apps)
    }

    fn windows(
        &self,
        app: &AppId,
        _deadline: &Deadline,
    ) -> Result<Vec<WindowSummary>, AdapterError> {
        self.answer(EngineCall::Windows { app: app.clone() })
    }

    fn model(
        &self,
        app: &AppId,
        window: Option<NodeId>,
        _deadline: &Deadline,
    ) -> Result<AppModel, AdapterError> {
        self.answer(EngineCall::Model {
            app: app.clone(),
            window,
        })
    }

    fn changes_since(
        &self,
        app: &AppId,
        version: u64,
        _deadline: &Deadline,
    ) -> Result<ChangesSince, AdapterError> {
        self.answer(EngineCall::ChangesSince {
            app: app.clone(),
            version,
        })
    }

    fn act(
        &self,
        app: &AppId,
        target: &Target,
        action: &EngineAction,
        _deadline: &Deadline,
    ) -> Result<ActionOutcome, AdapterError> {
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
    ) -> Result<Vec<SearchHit>, AdapterError> {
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
    ) -> Result<String, AdapterError> {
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
    ) -> Result<Vec<u8>, AdapterError> {
        self.answer(EngineCall::Screenshot {
            app: app.clone(),
            node,
        })
    }

    fn launch(&self, name: &str, _deadline: &Deadline) -> Result<AppId, AdapterError> {
        self.answer(EngineCall::Launch {
            name: name.to_string(),
        })
    }

    fn quit(&self, app: &AppId, _deadline: &Deadline) -> Result<Delivery, AdapterError> {
        self.answer(EngineCall::Quit { app: app.clone() })
    }

    fn focus(
        &self,
        app: &AppId,
        window: NodeId,
        _deadline: &Deadline,
    ) -> Result<Delivery, AdapterError> {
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
    ) -> Result<WaitOutcome, AdapterError> {
        self.answer(EngineCall::Wait {
            app: app.clone(),
            condition: condition.clone(),
        })
    }
}

#[cfg(test)]
#[path = "replay_engine_tests.rs"]
pub(crate) mod tests;
