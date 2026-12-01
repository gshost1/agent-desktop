use super::app_id::AppId;
use super::block::Block;
use super::node_id::NodeId;
use super::truncation::Truncation;
use super::window_model::WindowModel;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppModel {
    pub app: AppId,
    /// Increases by one per applied batch of changes; the cursor for `changes_since`.
    pub version: u64,
    pub windows: Vec<WindowModel>,
    /// Top-level menu titles only; a menu's items arrive with `MenuOpened`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menubar: Option<Block>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focused: Option<NodeId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncated: Option<Truncation>,
}
