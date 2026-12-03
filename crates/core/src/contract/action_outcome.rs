use super::app_model::AppModel;
use super::change_set::ChangeSet;
use super::delivery::Delivery;
use super::node_id::NodeId;
use super::readback::Readback;
use super::settle::Settle;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionOutcome {
    pub target: NodeId,
    pub delivery: Delivery,
    pub settle: Settle,
    pub changes: ChangeSet,
    /// The exact model at `changes.to`, when the action's final read produced one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<AppModel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub readback: Option<Readback>,
}
