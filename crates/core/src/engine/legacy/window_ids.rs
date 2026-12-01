use crate::NodeId;
use crate::engine::{id_assigner::IdAssigner, identity::node_table::NodeTable, node_key::NodeKey};

pub(super) struct WindowIds<'a> {
    pub(super) table: &'a mut NodeTable,
    pub(super) window: NodeId,
    pub(super) root: &'a str,
    pub(super) root_assigned: bool,
}

impl IdAssigner for WindowIds<'_> {
    fn assign(&mut self, key: &NodeKey) -> NodeId {
        if !self.root_assigned {
            self.root_assigned = true;
            return self.window;
        }
        match key {
            NodeKey::Path { pid, path } => {
                let path = path.strip_prefix(self.root).unwrap_or(path);
                self.table.assign(&NodeKey::Path {
                    pid: *pid,
                    path: format!("body:{}:{path}", self.window.0),
                })
            }
            NodeKey::Token { .. } => self.table.assign(key),
        }
    }
}
