use super::block::Block;
use super::control::Control;
use super::text_item::TextItem;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Item {
    Text(TextItem),
    Control(Control),
    Block(Block),
}
