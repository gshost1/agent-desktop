use crate::locator::live_locator::{ObservationRequest, ObservationRoot, ObservedTree};
use crate::{AccessibilityNode, AdapterError};

pub(super) fn observed_tree(
    root: &ObservationRoot<'_>,
    mut node: AccessibilityNode,
    request: &ObservationRequest,
) -> Result<ObservedTree, AdapterError> {
    if request.observation_mode.leave_rows_unread {
        leave_rows_unread(&mut node);
    }
    crate::adapter::observed_tree(root, node)
}

fn leave_rows_unread(node: &mut AccessibilityNode) {
    if crate::tree::roles::is_row_container_role(&node.role) {
        let count = node.children_count.or_else(|| {
            u32::try_from(node.children.len())
                .ok()
                .filter(|count| *count > 0)
        });
        node.children.clear();
        node.children_count = count;
        node.subtree_truncated = count.is_some();
        return;
    }
    for child in &mut node.children {
        leave_rows_unread(child);
    }
}
