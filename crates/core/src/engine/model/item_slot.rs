use crate::{Item, NodeId};

/// Where one item sits in a model: its parent block or window, its window or menubar, and its index there.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ItemSlot<'a> {
    pub item: &'a Item,
    pub parent: NodeId,
    pub container: NodeId,
    pub index: usize,
}
