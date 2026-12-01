use crate::AccessibilityNode;
use crate::tree::state::{SECURE, SECURE_VALUE_MASK, has_state};
use std::borrow::Cow;

fn is_secure(node: &AccessibilityNode) -> bool {
    has_state(&node.presentation.states, SECURE)
}

fn holds_secure(node: &AccessibilityNode) -> bool {
    is_secure(node) || node.children.iter().any(holds_secure)
}

fn strip_subtree(node: &mut AccessibilityNode) {
    node.identity.value = None;
    node.identity.name = None;
    node.identity.description = None;
    for child in &mut node.children {
        strip_subtree(child);
    }
}

fn mask_secure(node: &mut AccessibilityNode) {
    let raw = node.identity.value.take();
    let held = raw.as_deref().is_some_and(|value| !value.trim().is_empty());
    if raw.is_some() && node.identity.name == raw {
        node.identity.name = None;
    }
    node.identity.description = None;
    node.identity.value = held.then(|| SECURE_VALUE_MASK.to_string());
    for child in &mut node.children {
        strip_subtree(child);
    }
}

fn mask_tree(node: &mut AccessibilityNode) {
    if is_secure(node) {
        mask_secure(node);
        return;
    }
    for child in &mut node.children {
        mask_tree(child);
    }
}

/// The tree as projection may see it: a secure field keeps only the mask for its value, loses its description and
/// any name that repeats its value, and everything beneath it loses its text, because web and Electron wrappers put
/// the typed characters in descendants or echo them into the accessible name. A tree with no secure node is
/// borrowed unchanged. Failing closed on a field whose role could not be read is the adapter's job: it never reads
/// that field's value (macOS: `should_read_value`), so projection only sees the `secure` state it reports.
pub(crate) fn without_secrets(root: &AccessibilityNode) -> Cow<'_, AccessibilityNode> {
    if !holds_secure(root) {
        return Cow::Borrowed(root);
    }
    let mut owned = root.clone();
    mask_tree(&mut owned);
    Cow::Owned(owned)
}

#[cfg(test)]
#[path = "secret_text_tests.rs"]
mod tests;
