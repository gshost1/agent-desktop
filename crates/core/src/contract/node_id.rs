use serde::{Deserialize, Serialize};

/// One per (pid, AX element), assigned by the engine and never reused while the engine lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NodeId(pub u64);
