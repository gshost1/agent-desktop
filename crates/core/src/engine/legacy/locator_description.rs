use crate::AccessibilityNode;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Serialize, Deserialize)]
pub(super) struct LocatorDescription {
    pub(super) text: String,
    pub(super) supplies_name: bool,
}

pub(super) fn references_using_fallback_names(root: &AccessibilityNode) -> HashSet<&str> {
    let mut fallbacks = HashSet::new();
    collect(root, &mut fallbacks);
    fallbacks
}

fn collect<'a>(node: &'a AccessibilityNode, fallbacks: &mut HashSet<&'a str>) {
    if let Some(reference) = node.ref_id.as_deref()
        && node
            .identity
            .description
            .as_ref()
            .is_some_and(|text| !text.trim().is_empty())
        && node
            .identity
            .name
            .as_ref()
            .is_none_or(|name| name.trim().is_empty())
    {
        fallbacks.insert(reference);
    }
    for child in &node.children {
        collect(child, fallbacks);
    }
}
