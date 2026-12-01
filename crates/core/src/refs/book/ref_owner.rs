use serde::{Deserialize, Serialize};

use crate::contract::app_id::AppId;
use crate::contract::node_id::NodeId;

/// The element a ref names: an engine node of one app. Two apps never share a ref number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefOwner {
    pub app: AppId,
    pub id: NodeId,
}
