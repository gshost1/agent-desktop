use super::search_hit::SearchHit;
use super::truncation::Truncation;
use serde::{Deserialize, Serialize};

/// A search's hits, and what the engine could not read while finding them, with the same meaning as on the model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchOut {
    pub hits: Vec<SearchHit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncated: Option<Truncation>,
}
