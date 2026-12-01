use super::node_id::NodeId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockKind {
    Group,
    List,
    Table,
    Row,
    Outline,
    Toolbar,
    TabGroup,
    Menu,
    WebArea,
    /// What a control holds: placed right after that control, so `snap --root eN` can show "the control and what
    /// it holds" without the model carrying child links on `Control`.
    Held {
        owner: NodeId,
    },
    Other(String),
}
