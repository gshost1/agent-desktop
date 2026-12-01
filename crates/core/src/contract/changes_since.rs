use super::change_set::ChangeSet;
use serde::{Deserialize, Serialize};

/// `Gone` when the engine no longer holds the requested version; the surface then prints the full view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChangesSince {
    Changes(ChangeSet),
    Gone,
}
