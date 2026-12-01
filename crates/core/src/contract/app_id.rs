use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppId {
    pub pid: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_id: Option<String>,
    pub name: String,
    /// The process start time in milliseconds since the Unix epoch, so a reused pid is a different app.
    pub started_ms: u64,
}
