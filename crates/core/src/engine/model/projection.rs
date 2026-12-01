use crate::{AppModel, NodeId};

/// The projected model together with the snapshot ref and accessible description attached to each projected node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Projection {
    pub model: AppModel,
    pub refs: Vec<(NodeId, String)>,
    pub descriptions: Vec<(NodeId, String)>,
}
