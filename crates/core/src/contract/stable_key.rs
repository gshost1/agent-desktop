use serde::{Deserialize, Serialize};

/// A key meant to match the same element across visits; `ambiguous` when two live elements share it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StableKey {
    pub key: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ambiguous: bool,
}
