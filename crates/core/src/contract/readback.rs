use super::node_id::NodeId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Readback {
    Value { value: String },
    Scroll { moved: bool, at_end: bool },
    Focus { id: NodeId },
}
