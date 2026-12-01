use crate::WaitOutcome;

#[derive(Debug)]
pub struct WaitReply {
    pub outcome: WaitOutcome,
    pub arguments: String,
    pub notes: String,
}

impl WaitReply {
    pub(crate) fn text(&self) -> String {
        format!("ok wait {}\n{}", self.arguments, self.notes)
    }
}
