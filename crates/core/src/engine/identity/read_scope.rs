use crate::engine::model::projector::escape_segment;
use crate::engine::node_key::NodeKey;

/// Identifies which keys were actually re-read in a pass so unseen keys in other windows or pids do not age.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReadScope {
    pub pid: i32,
    pub window_keys: Vec<String>,
}

impl ReadScope {
    pub(crate) fn full_app(pid: i32) -> Self {
        Self {
            pid,
            window_keys: Vec::new(),
        }
    }

    pub(crate) fn windows(pid: i32, window_keys: Vec<String>) -> Self {
        Self { pid, window_keys }
    }

    /// True when `key` belongs to this read's pid and (when `window_keys` is non-empty) one of its windows.
    pub(crate) fn matches(&self, key: &NodeKey) -> bool {
        match key {
            NodeKey::Token { pid, .. } => *pid == self.pid && self.window_keys.is_empty(),
            NodeKey::Path { pid, path } => {
                if *pid != self.pid {
                    return false;
                }
                if self.window_keys.is_empty() {
                    return true;
                }
                let Some(root_key) = path_window_key(path) else {
                    return false;
                };
                self.window_keys
                    .iter()
                    .any(|expected| escape_segment(expected) == root_key)
            }
        }
    }
}

fn path_window_key(path: &str) -> Option<&str> {
    let root = path.split('/').next()?;
    let after_role = root.split_once(':')?.1;
    after_role.rsplit_once('#').map(|(key, _)| key)
}
