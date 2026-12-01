use crate::NodeId;
use crate::engine::node_key::NodeKey;

/// Hands out the `NodeId` for an element key: the same id every time the key is seen, a new one on first sight.
/// The model builder calls it while it projects a tree; the identity table implements it.
pub trait IdAssigner {
    fn assign(&mut self, key: &NodeKey) -> NodeId;
}
