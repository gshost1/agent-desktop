use serde_json::Value;

use crate::Observation;

use super::reply_refs::ReplyRefs;

#[derive(Debug)]
pub struct ViewReply {
    pub observation: Observation,
    pub refs: ReplyRefs,
    pub notes: Vec<String>,
    pub text: String,
    pub selection: Option<Value>,
}
