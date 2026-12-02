use crate::AccessibilityNode;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct LocatorDescription {
    pub(super) text: String,
    pub(super) supplies_name: bool,
}

pub(super) fn uses_fallback_name(node: &AccessibilityNode) -> bool {
    node.identity
        .description
        .as_ref()
        .is_some_and(|text| !text.trim().is_empty())
        && node
            .identity
            .name
            .as_ref()
            .is_none_or(|name| name.trim().is_empty())
}
