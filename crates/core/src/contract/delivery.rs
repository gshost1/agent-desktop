use super::refusal_code::RefusalCode;
use serde::{Deserialize, Serialize};

/// `Verified` needs a postcondition read. `NotDelivered` means the effect was already present, so nothing was
/// sent; a refusal before delivery is an `EngineError` instead. Once input was sent, an error is `Uncertain`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Delivery {
    Verified { signal: String },
    Delivered,
    NotDelivered { signal: String },
    Uncertain { code: RefusalCode, message: String },
}
