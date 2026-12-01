use super::node_id::NodeId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EngineLocator {
    Match {
        name: Option<String>,
        role: Option<String>,
        text: Option<String>,
        within: Option<NodeId>,
        nth: Option<u32>,
        after: Option<NodeId>,
    },
    MenuPath {
        segments: Vec<String>,
    },
}
