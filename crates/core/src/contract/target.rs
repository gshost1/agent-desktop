use super::engine_locator::EngineLocator;
use super::node_id::NodeId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Target {
    Id { id: NodeId },
    Locate { locator: EngineLocator },
}
