use super::action_outcome::ActionOutcome;
use super::app_id::AppId;
use super::app_model::AppModel;
use super::changes_since::ChangesSince;
use super::delivery::Delivery;
use super::engine_action::EngineAction;
use super::node_id::NodeId;
use super::search_hit::SearchHit;
use super::target::Target;
use super::wait_condition::WaitCondition;
use super::wait_outcome::WaitOutcome;
use super::window_summary::WindowSummary;
use crate::{AdapterError, Deadline};

/// The seam between the engine, which reads and drives apps, and the surface, which prints and numbers refs.
/// Every method defaults to `PLATFORM_NOT_SUPPORTED`, so the non-macOS stub implements nothing.
pub trait Engine {
    fn apps(&self, _deadline: &Deadline) -> Result<Vec<AppId>, AdapterError> {
        Err(AdapterError::not_supported("apps"))
    }

    fn windows(
        &self,
        _app: &AppId,
        _deadline: &Deadline,
    ) -> Result<Vec<WindowSummary>, AdapterError> {
        Err(AdapterError::not_supported("windows"))
    }

    /// A model no older than the freshness rule allows: the target window is re-read before it is returned.
    fn model(
        &self,
        _app: &AppId,
        _window: Option<NodeId>,
        _deadline: &Deadline,
    ) -> Result<AppModel, AdapterError> {
        Err(AdapterError::not_supported("model"))
    }

    fn changes_since(
        &self,
        _app: &AppId,
        _version: u64,
        _deadline: &Deadline,
    ) -> Result<ChangesSince, AdapterError> {
        Err(AdapterError::not_supported("changes_since"))
    }

    fn act(
        &self,
        _app: &AppId,
        _target: &Target,
        _action: &EngineAction,
        _deadline: &Deadline,
    ) -> Result<ActionOutcome, AdapterError> {
        Err(AdapterError::not_supported("act"))
    }

    fn search(
        &self,
        _app: &AppId,
        _text: &str,
        _role: Option<&str>,
        _deadline: &Deadline,
    ) -> Result<Vec<SearchHit>, AdapterError> {
        Err(AdapterError::not_supported("search"))
    }

    fn read(
        &self,
        _app: &AppId,
        _scope: Option<NodeId>,
        _deadline: &Deadline,
    ) -> Result<String, AdapterError> {
        Err(AdapterError::not_supported("read"))
    }

    /// PNG bytes of the app's focused window, or of one element.
    fn screenshot(
        &self,
        _app: &AppId,
        _node: Option<NodeId>,
        _deadline: &Deadline,
    ) -> Result<Vec<u8>, AdapterError> {
        Err(AdapterError::not_supported("screenshot"))
    }

    fn launch(&self, _name: &str, _deadline: &Deadline) -> Result<AppId, AdapterError> {
        Err(AdapterError::not_supported("launch"))
    }

    fn quit(&self, _app: &AppId, _deadline: &Deadline) -> Result<Delivery, AdapterError> {
        Err(AdapterError::not_supported("quit"))
    }

    fn focus(
        &self,
        _app: &AppId,
        _window: NodeId,
        _deadline: &Deadline,
    ) -> Result<Delivery, AdapterError> {
        Err(AdapterError::not_supported("focus"))
    }

    fn wait(
        &self,
        _app: &AppId,
        _condition: &WaitCondition,
        _deadline: &Deadline,
    ) -> Result<WaitOutcome, AdapterError> {
        Err(AdapterError::not_supported("wait"))
    }
}
