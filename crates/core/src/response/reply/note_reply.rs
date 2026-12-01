use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct NoteReply {
    pub receipt: String,
    pub notes: Vec<String>,
}
