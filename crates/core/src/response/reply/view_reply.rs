use crate::{NodeId, Observation};

use super::reply_refs::ReplyRefs;

#[derive(Debug)]
pub struct ViewReply {
    pub observation: Observation,
    pub refs: ReplyRefs,
    pub notes: Vec<String>,
    pub from: Option<u64>,
    pub to: Option<u64>,
    pub rows: Option<(u32, Option<u32>)>,
    pub root: Option<NodeId>,
}
