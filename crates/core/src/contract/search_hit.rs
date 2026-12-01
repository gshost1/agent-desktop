use super::node_id::NodeId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchHit {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<NodeId>,
    pub text: String,
    pub visible: bool,
    /// The hit's block ancestors, outermost first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<NodeId>,
    /// The control that reveals a hidden hit, when one exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expander: Option<NodeId>,
}
