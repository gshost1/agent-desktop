use crate::{AppModel, NodeId};

/// A projected model plus, for every projected node that carried a snapshot ref, its `NodeId` and that ref.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Projection {
    pub model: AppModel,
    pub refs: Vec<(NodeId, String)>,
}
