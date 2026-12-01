use super::block::Block;
use super::item::Item;
use super::node_id::NodeId;
use super::window_model::WindowModel;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Change {
    Added {
        parent: NodeId,
        after: Option<NodeId>,
        item: Item,
    },
    Removed {
        id: NodeId,
    },
    Text {
        id: NodeId,
        old: String,
        new: String,
    },
    Value {
        id: NodeId,
        old: Option<String>,
        new: Option<String>,
    },
    States {
        id: NodeId,
        added: Vec<String>,
        removed: Vec<String>,
    },
    Moved {
        id: NodeId,
        parent: NodeId,
        after: Option<NodeId>,
    },
    Title {
        window: NodeId,
        old: String,
        new: String,
    },
    WindowOpened {
        window: WindowModel,
    },
    WindowClosed {
        id: NodeId,
    },
    Focus {
        from: Option<NodeId>,
        to: Option<NodeId>,
    },
    MenuOpened {
        menu: Block,
    },
    MenuClosed {
        id: NodeId,
    },
}
