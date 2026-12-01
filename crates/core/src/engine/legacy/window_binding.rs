use crate::NodeId;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub(crate) struct WindowBinding {
    pub(crate) id: NodeId,
    pub(crate) window_id: String,
}
