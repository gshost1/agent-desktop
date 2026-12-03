use super::{verb_error::VerbError, verb_reply::Reply};

#[derive(Debug)]
pub struct StepReply {
    pub line: usize,
    pub command: &'static str,
    pub result: Result<Reply, VerbError>,
    pub steps_after: usize,
}
