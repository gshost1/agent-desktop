use crate::{NodeId, RoleWord};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ControlSite {
    pub(crate) parent: NodeId,
    pub(crate) id: NodeId,
    pub(crate) role: RoleWord,
    pub(crate) key: String,
    pub(crate) ambiguous: bool,
}

impl ControlSite {
    pub(crate) fn same_slot(&self, other: &ControlSite) -> bool {
        self.parent == other.parent && self.role == other.role && self.key == other.key
    }
}
