use serde::{Deserialize, Serialize};

/// `Verified` needs a postcondition read. Once input was sent, an outcome is never `NotDelivered`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Delivery {
    Verified { signal: String },
    Delivered,
    NotDelivered { code: String },
    Uncertain { code: String },
}
