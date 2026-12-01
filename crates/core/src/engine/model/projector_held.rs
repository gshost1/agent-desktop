//! A control and what it holds: the control is one item, and the actionable elements inside it follow as a
//! `Held` block that names the control as its owner, so a view can render the control with its contents.

use super::{Projector, child_paths, is_control, is_scroll_bar};
use crate::engine::node_key::NodeKey;
use crate::{AccessibilityNode, AdapterError, Block, BlockKind, Item, NodeId};

impl Projector<'_> {
    pub(super) fn visit_control(
        &mut self,
        node: &AccessibilityNode,
        path: &str,
        labels: &mut Vec<String>,
    ) -> Result<Vec<Item>, AdapterError> {
        let id = self.claim_id(node, path)?;
        let control = self.control(node, id, labels, super::option_names(node));
        let mut held = Vec::new();
        self.collect_controls(node, path, labels, &mut held)?;
        let mut items = vec![Item::Control(control)];
        if !held.is_empty() {
            items.push(Item::Block(Block {
                id: self.claim_held_id(node, path)?,
                kind: BlockKind::Held { owner: id },
                label: None,
                items: held,
                rows_below: None,
            }));
        }
        Ok(items)
    }

    fn collect_controls(
        &mut self,
        node: &AccessibilityNode,
        path: &str,
        labels: &mut Vec<String>,
        out: &mut Vec<Item>,
    ) -> Result<(), AdapterError> {
        let paths = child_paths(node, path);
        for (child, child_path) in node.children.iter().zip(&paths) {
            if is_scroll_bar(child) {
                continue;
            }
            if is_control(child) {
                out.extend(self.visit(child, child_path, labels)?);
            } else {
                self.collect_controls(child, child_path, labels, out)?;
            }
        }
        Ok(())
    }

    /// The held block has no accessibility element of its own, so its id is derived from the owner's own key
    /// (token or path): it stays as stable as the owner's id, and a duplicate in one pass gets a fresh id.
    fn claim_held_id(
        &mut self,
        owner: &AccessibilityNode,
        path: &str,
    ) -> Result<NodeId, AdapterError> {
        let base = match self.key(owner, path) {
            NodeKey::Token { token, .. } => format!("held-of-token:{token}"),
            NodeKey::Path { path, .. } => format!("held-of-path:{path}"),
        };
        let mut attempt = 0usize;
        loop {
            let key = NodeKey::Path {
                pid: self.pid,
                path: if attempt == 0 {
                    base.clone()
                } else {
                    format!("{base}#dup{attempt}")
                },
            };
            let id = self.ids.assign(&key)?;
            if self.seen_ids.insert(id) {
                return Ok(id);
            }
            attempt += 1;
        }
    }
}

#[cfg(test)]
#[path = "projector_held_tests.rs"]
mod tests;
