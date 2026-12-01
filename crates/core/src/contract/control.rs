use super::control_state::ControlState;
use super::node_id::NodeId;
use super::role_word::RoleWord;
use super::stable_key::StableKey;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Control {
    pub id: NodeId,
    pub stable: StableKey,
    pub role: RoleWord,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    pub state: ControlState,
    /// Set when the engine kept this id for a new element with the same unique key under the same parent.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rebound: bool,
}
