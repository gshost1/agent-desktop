use std::sync::Mutex;

use serde::Serialize;

use super::engine_call::EngineCall;
use super::recorded_call::RecordedCall;
use super::recorded_result::RecordedResult;
use super::recording::Recording;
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

/// Wraps any engine, passes every call through unchanged and keeps the call and its result for a `Recording`.
pub struct RecordingEngine<E> {
    inner: E,
    calls: Mutex<Vec<RecordedCall>>,
}

impl<E: Engine> RecordingEngine<E> {
    pub fn new(inner: E) -> Self {
        Self {
            inner,
            calls: Mutex::new(Vec::new()),
        }
    }

    pub fn recording(&self) -> Recording {
        let calls = self
            .calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Recording::new(calls.clone())
    }

    fn record<T: Serialize>(
        &self,
        call: EngineCall,
        result: Result<T, EngineError>,
    ) -> Result<T, EngineError> {
        let recorded = match &result {
            Ok(value) => match serde_json::to_value(value) {
                Ok(value) => RecordedResult::Ok { value },
                Err(err) => RecordedResult::Unrecordable {
                    reason: err.to_string(),
                },
            },
            Err(error) => RecordedResult::Err {
                error: error.clone(),
            },
        };
        self.calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(RecordedCall {
                call,
                result: recorded,
            });
        result
    }
}

impl<E: Engine> Engine for RecordingEngine<E> {
    fn apps(&self, deadline: &Deadline) -> Result<Vec<AppId>, EngineError> {
        self.record(EngineCall::Apps, self.inner.apps(deadline))
    }

    fn windows(&self, app: &AppId, deadline: &Deadline) -> Result<Vec<WindowSummary>, EngineError> {
        let result = self.inner.windows(app, deadline);
        self.record(EngineCall::Windows { app: app.clone() }, result)
    }

    fn model(
        &self,
        app: &AppId,
        window: Option<NodeId>,
        deadline: &Deadline,
    ) -> Result<AppModel, EngineError> {
        let result = self.inner.model(app, window, deadline);
        let call = EngineCall::Model {
            app: app.clone(),
            window,
        };
        self.record(call, result)
    }

    fn observe(
        &self,
        app: &AppId,
        window: Option<NodeId>,
        since: Option<u64>,
        deadline: &Deadline,
    ) -> Result<Observation, EngineError> {
        let result = self.inner.observe(app, window, since, deadline);
        let call = EngineCall::Observe {
            app: app.clone(),
            window,
            since,
        };
        self.record(call, result)
    }

    fn changes_since(
        &self,
        app: &AppId,
        version: u64,
        deadline: &Deadline,
    ) -> Result<ChangesSince, EngineError> {
        let result = self.inner.changes_since(app, version, deadline);
        let call = EngineCall::ChangesSince {
            app: app.clone(),
            version,
        };
        self.record(call, result)
    }

    fn locate(
        &self,
        app: &AppId,
        locator: &EngineLocator,
        deadline: &Deadline,
    ) -> Result<Vec<NodeId>, EngineError> {
        let result = self.inner.locate(app, locator, deadline);
        let call = EngineCall::Locate {
            app: app.clone(),
            locator: locator.clone(),
        };
        self.record(call, result)
    }

    fn act(
        &self,
        app: &AppId,
        target: &Target,
        action: &EngineAction,
        deadline: &Deadline,
    ) -> Result<ActionOutcome, EngineError> {
        let result = self.inner.act(app, target, action, deadline);
        let call = EngineCall::Act {
            app: app.clone(),
            target: target.clone(),
            action: action.clone(),
        };
        self.record(call, result)
    }

    fn search(
        &self,
        app: &AppId,
        text: &str,
        role: Option<&str>,
        deadline: &Deadline,
    ) -> Result<SearchOut, EngineError> {
        let result = self.inner.search(app, text, role, deadline);
        let call = EngineCall::Search {
            app: app.clone(),
            text: text.to_string(),
            role: role.map(str::to_string),
        };
        self.record(call, result)
    }

    fn read(
        &self,
        app: &AppId,
        scope: Option<NodeId>,
        deadline: &Deadline,
    ) -> Result<ReadOut, EngineError> {
        let result = self.inner.read(app, scope, deadline);
        let call = EngineCall::Read {
            app: app.clone(),
            scope,
        };
        self.record(call, result)
    }

    fn screenshot(
        &self,
        app: &AppId,
        node: Option<NodeId>,
        deadline: &Deadline,
    ) -> Result<Vec<u8>, EngineError> {
        let result = self.inner.screenshot(app, node, deadline);
        let call = EngineCall::Screenshot {
            app: app.clone(),
            node,
        };
        self.record(call, result)
    }

    fn launch(&self, name: &str, deadline: &Deadline) -> Result<AppId, EngineError> {
        let result = self.inner.launch(name, deadline);
        let call = EngineCall::Launch {
            name: name.to_string(),
        };
        self.record(call, result)
    }

    fn quit(&self, app: &AppId, deadline: &Deadline) -> Result<Delivery, EngineError> {
        let result = self.inner.quit(app, deadline);
        self.record(EngineCall::Quit { app: app.clone() }, result)
    }

    fn focus(
        &self,
        app: &AppId,
        window: NodeId,
        deadline: &Deadline,
    ) -> Result<Delivery, EngineError> {
        let result = self.inner.focus(app, window, deadline);
        let call = EngineCall::Focus {
            app: app.clone(),
            window,
        };
        self.record(call, result)
    }

    fn wait(
        &self,
        app: &AppId,
        condition: &WaitCondition,
        deadline: &Deadline,
    ) -> Result<WaitOutcome, EngineError> {
        let result = self.inner.wait(app, condition, deadline);
        let call = EngineCall::Wait {
            app: app.clone(),
            condition: condition.clone(),
        };
        self.record(call, result)
    }
}

#[cfg(test)]
#[path = "recording_engine_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "recording_engine_roundtrip_tests.rs"]
mod roundtrip_tests;
