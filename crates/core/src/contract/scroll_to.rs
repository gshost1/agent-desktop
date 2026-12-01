use super::node_id::NodeId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ScrollTo {
    Up { amount: u32 },
    Down { amount: u32 },
    Left { amount: u32 },
    Right { amount: u32 },
    Into { id: NodeId },
}
