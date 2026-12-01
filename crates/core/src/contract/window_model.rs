use super::block::Block;
use super::node_id::NodeId;
use super::window_kind::WindowKind;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowModel {
    pub id: NodeId,
    pub kind: WindowKind,
    pub title: String,
    pub on_screen: bool,
    pub body: Block,
}
