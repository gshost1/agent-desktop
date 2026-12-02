use super::action_outcome::ActionOutcome;
use super::app_id::AppId;
use super::app_model::AppModel;
use super::changes_since::ChangesSince;
use super::delivery::Delivery;
use super::engine_action::EngineAction;
use super::engine_error::EngineError;
use super::engine_locator::EngineLocator;
use super::node_id::NodeId;
use super::observation::Observation;
use super::read_out::ReadOut;
use super::search_out::SearchOut;
use super::target::Target;
use super::wait_condition::WaitCondition;
use super::wait_outcome::WaitOutcome;
use super::window_summary::WindowSummary;
use crate::Deadline;

/// The seam between the engine, which reads and drives apps, and the surface, which prints and numbers refs.
/// Every method defaults to `platform_not_supported`, so the non-macOS stub implements nothing.
/// A refusal before delivery is `Err`; an action whose effect was already present is `Ok` with `NotDelivered`;
/// an error after input was sent is `Ok` with `Uncertain`. A `wait` that runs out of time is `Ok` with `met: false`.
pub trait Engine: Send + Sync {
    fn apps(&self, _deadline: &Deadline) -> Result<Vec<AppId>, EngineError> {
        Err(EngineError::not_supported("apps"))
    }

    fn windows(
        &self,
        _app: &AppId,
        _deadline: &Deadline,
    ) -> Result<Vec<WindowSummary>, EngineError> {
        Err(EngineError::not_supported("windows"))
    }

    /// A model no older than the freshness rule allows: the target window is re-read before it is returned.
    fn model(
        &self,
        _app: &AppId,
        _window: Option<NodeId>,
        _deadline: &Deadline,
    ) -> Result<AppModel, EngineError> {
        Err(EngineError::not_supported("model"))
    }

    /// The model and the changes since `since`, both at the same version.
    fn observe(
        &self,
        _app: &AppId,
        _window: Option<NodeId>,
        _since: Option<u64>,
        _deadline: &Deadline,
    ) -> Result<Observation, EngineError> {
        Err(EngineError::not_supported("observe"))
    }

    fn changes_since(
        &self,
        _app: &AppId,
        _version: u64,
        _deadline: &Deadline,
    ) -> Result<ChangesSince, EngineError> {
        Err(EngineError::not_supported("changes_since"))
    }

    fn act(
        &self,
        _app: &AppId,
        _target: &Target,
        _action: &EngineAction,
        _deadline: &Deadline,
    ) -> Result<ActionOutcome, EngineError> {
        Err(EngineError::not_supported("act"))
    }

    /// Every match of a locator under the engine's rules; the surface never resolves names itself.
    fn locate(
        &self,
        _app: &AppId,
        _locator: &EngineLocator,
        _deadline: &Deadline,
    ) -> Result<Vec<NodeId>, EngineError> {
        Err(EngineError::not_supported("locate"))
    }

    fn search(
        &self,
        _app: &AppId,
        _text: &str,
        _role: Option<&str>,
        _deadline: &Deadline,
    ) -> Result<SearchOut, EngineError> {
        Err(EngineError::not_supported("search"))
    }

    fn read(
        &self,
        _app: &AppId,
        _scope: Option<NodeId>,
        _deadline: &Deadline,
    ) -> Result<ReadOut, EngineError> {
        Err(EngineError::not_supported("read"))
    }

    /// PNG bytes of the app's focused window, or of one element.
    fn screenshot(
        &self,
        _app: &AppId,
        _node: Option<NodeId>,
        _deadline: &Deadline,
    ) -> Result<Vec<u8>, EngineError> {
        Err(EngineError::not_supported("screenshot"))
    }

    fn launch(&self, _name: &str, _deadline: &Deadline) -> Result<AppId, EngineError> {
        Err(EngineError::not_supported("launch"))
    }

    fn quit(&self, _app: &AppId, _deadline: &Deadline) -> Result<Delivery, EngineError> {
        Err(EngineError::not_supported("quit"))
    }

    fn focus(
        &self,
        _app: &AppId,
        _window: NodeId,
        _deadline: &Deadline,
    ) -> Result<Delivery, EngineError> {
        Err(EngineError::not_supported("focus"))
    }

    fn wait(
        &self,
        _app: &AppId,
        _condition: &WaitCondition,
        _deadline: &Deadline,
    ) -> Result<WaitOutcome, EngineError> {
        Err(EngineError::not_supported("wait"))
    }
}
