use crate::engine::{id_assigner::IdAssigner, identity::node_table::NodeTable, node_key::NodeKey};
use crate::{AdapterError, NodeId};

pub(super) struct WindowIds<'a> {
    pub(super) table: &'a mut NodeTable,
    pub(super) window: NodeId,
    pub(super) root_assigned: bool,
}

impl IdAssigner for WindowIds<'_> {
    fn assign(&mut self, key: &NodeKey) -> Result<NodeId, AdapterError> {
        if !self.root_assigned {
            self.root_assigned = true;
            return Ok(self.window);
        }
        match key {
            NodeKey::Path { pid, path } => {
                let path = path.find('/').map_or(path.as_str(), |start| &path[start..]);
                self.table.assign(&NodeKey::Path {
                    pid: *pid,
                    path: format!("body:{}:{path}", self.window.0),
                })
            }
            NodeKey::Token { .. } => self.table.assign(key),
        }
    }
}
