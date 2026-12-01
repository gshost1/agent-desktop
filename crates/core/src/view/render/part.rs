use crate::{Control, NodeId};

pub(super) enum Part<'a> {
    Text(String),
    Control(&'a Control),
    Scroll(Vec<NodeId>),
}
