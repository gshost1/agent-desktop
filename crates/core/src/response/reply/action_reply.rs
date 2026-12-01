use crate::ActionOutcome;

use super::reply_refs::ReplyRefs;

#[derive(Debug)]
pub struct ActionReply {
    pub outcomes: Vec<ActionOutcome>,
    pub refs: ReplyRefs,
}
