use crate::NodeId;
use crate::engine::node_key::NodeKey;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct NodeTableEntry {
    pub(crate) key: NodeKey,
    pub(crate) id: NodeId,
}
