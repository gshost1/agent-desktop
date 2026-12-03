use crate::WaitOutcome;

use super::reply_refs::ReplyRefs;

#[derive(Debug)]
pub struct WaitReply {
    pub outcome: WaitOutcome,
    pub arguments: String,
    pub notes: String,
    pub effects: String,
    pub refs: ReplyRefs,
}

impl WaitReply {
    pub(crate) fn text(&self) -> String {
        format!("ok wait {}\n{}{}", self.arguments, self.notes, self.effects)
    }
}
