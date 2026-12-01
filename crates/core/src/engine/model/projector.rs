use super::block_kind_for::{block_kind_for, is_elidable};
use super::item_walk::item_id;
use super::node_text::{control_name, is_shown, option_names, own_label, own_text};
use super::role_word::{role_word, role_word_text};
use crate::tree::roles::is_interactive_role;
use crate::tree::state::{FOCUSED, has_state};
use crate::{
    AccessibilityNode, Block, BlockKind, Control, ControlState, IdAssigner, Item, NodeId, NodeKey,
    StableKey, TextItem,
};
use std::collections::{HashMap, HashSet};

/// Walks one app's accessibility trees and builds elided items, handing out ids through the assigner.
pub(crate) struct Projector<'a> {
    pid: i32,
    ids: &'a mut dyn IdAssigner,
    refs: Vec<(NodeId, String)>,
    focused: Option<NodeId>,
    focus_claimed: bool,
    scope: String,
    seen_tokens: HashSet<String>,
}

fn is_control(node: &AccessibilityNode) -> bool {
    node.ref_id.is_some() || is_interactive_role(&node.role)
}

fn segment(
    node: &AccessibilityNode,
    name: &str,
    counts: &mut HashMap<(String, String), usize>,
) -> String {
    let slot = counts
        .entry((node.role.clone(), name.to_string()))
        .or_insert(0);
    let segment = format!("{}:{}#{}", node.role, name, slot);
    *slot += 1;
    segment
}

/// The path segment of each child: `role:name#k`, k counting earlier siblings with the same role and name.
pub(crate) fn child_paths(node: &AccessibilityNode, path: &str) -> Vec<String> {
    let mut counts = HashMap::new();
    node.children
        .iter()
        .map(|child| {
            let name = child.identity.name.as_deref().unwrap_or_default();
            format!("{path}/{}", segment(child, name, &mut counts))
        })
        .collect()
}

impl<'a> Projector<'a> {
    pub(crate) fn new(pid: i32, ids: &'a mut dyn IdAssigner) -> Self {
        Self {
            pid,
            ids,
            refs: Vec::new(),
            focused: None,
            focus_claimed: false,
            scope: String::new(),
            seen_tokens: HashSet::new(),
        }
    }

    /// Sets the `{app}|{window kind}:{title}` prefix of the stable keys built next.
    pub(crate) fn set_scope(&mut self, scope: String) {
        self.scope = scope;
    }

    pub(crate) fn finish(self) -> (Vec<(NodeId, String)>, Option<NodeId>) {
        (self.refs, self.focused)
    }

    fn key(&self, node: &AccessibilityNode, path: &str) -> NodeKey {
        match &node.identity.retained_object {
            Some(token) => NodeKey::Token {
                pid: self.pid,
                token: token.clone(),
            },
            None => NodeKey::Path {
                pid: self.pid,
                path: path.to_string(),
            },
        }
    }

    /// The id of a node, or `None` when its remote token was already projected in this pass.
    pub(crate) fn claim_id(&mut self, node: &AccessibilityNode, path: &str) -> Option<NodeId> {
        if let Some(token) = &node.identity.retained_object
            && !self.seen_tokens.insert(token.clone())
        {
            return None;
        }
        Some(self.ids.assign(&self.key(node, path)))
    }

    /// Claims focus for `node` when it is the first focused node in document order.
    pub(crate) fn claims_focus(&mut self, node: &AccessibilityNode) -> bool {
        let claims = !self.focus_claimed && has_state(&node.presentation.states, FOCUSED);
        self.focus_claimed |= claims;
        claims
    }

    pub(crate) fn set_focused(&mut self, id: Option<NodeId>) {
        self.focused = id;
    }

    /// Projects one node to zero, one or (for a control with controls inside) several items.
    pub(crate) fn visit(
        &mut self,
        node: &AccessibilityNode,
        path: &str,
        labels: &mut Vec<String>,
    ) -> Vec<Item> {
        if let Some(token) = &node.identity.retained_object
            && self.seen_tokens.contains(token)
        {
            return Vec::new();
        }
        let claims = self.claims_focus(node);
        let items = if is_control(node) {
            self.visit_control(node, path, labels)
        } else {
            self.visit_container(node, path, labels)
        };
        if claims {
            if let Some(first) = items.first() {
                self.focused = Some(item_id(first));
            } else {
                self.focus_claimed = false;
            }
        }
        items
    }

    pub(crate) fn visit_children(
        &mut self,
        node: &AccessibilityNode,
        path: &str,
        labels: &mut Vec<String>,
    ) -> Vec<Item> {
        let paths = child_paths(node, path);
        let mut items = Vec::new();
        for (child, child_path) in node.children.iter().zip(&paths) {
            items.extend(self.visit(child, child_path, labels));
        }
        items
    }

    fn visit_control(
        &mut self,
        node: &AccessibilityNode,
        path: &str,
        labels: &mut Vec<String>,
    ) -> Vec<Item> {
        let Some(id) = self.claim_id(node, path) else {
            return Vec::new();
        };
        let control = self.control(node, id, labels, option_names(node));
        let mut items = vec![Item::Control(control)];
        self.collect_controls(node, path, labels, &mut items);
        items
    }

    fn collect_controls(
        &mut self,
        node: &AccessibilityNode,
        path: &str,
        labels: &mut Vec<String>,
        out: &mut Vec<Item>,
    ) {
        let paths = child_paths(node, path);
        for (child, child_path) in node.children.iter().zip(&paths) {
            if is_control(child) {
                out.extend(self.visit(child, child_path, labels));
            } else {
                self.collect_controls(child, child_path, labels, out);
            }
        }
    }

    fn visit_container(
        &mut self,
        node: &AccessibilityNode,
        path: &str,
        labels: &mut Vec<String>,
    ) -> Vec<Item> {
        let label = own_label(node).map(str::to_string);
        if let Some(label) = &label {
            labels.push(label.clone());
        }
        let items = self.visit_children(node, path, labels);
        if label.is_some() {
            labels.pop();
        }
        if items.is_empty() {
            return match own_text(node).map(str::to_string) {
                Some(text) => self
                    .claim_id(node, path)
                    .map(|id| vec![Item::Text(TextItem { id, text })])
                    .unwrap_or_default(),
                None => Vec::new(),
            };
        }
        let kind = block_kind_for(&node.role);
        if is_elidable(&kind)
            && label.is_none()
            && node.presentation.available_actions.is_empty()
            && items.len() == 1
        {
            return items;
        }
        match self.claim_id(node, path) {
            Some(id) => vec![Item::Block(Block {
                id,
                kind,
                label,
                items,
            })],
            None => items,
        }
    }

    /// Builds the control for `node`, recording its snapshot ref against `id`.
    pub(crate) fn control(
        &mut self,
        node: &AccessibilityNode,
        id: NodeId,
        labels: &[String],
        options: Option<Vec<String>>,
    ) -> Control {
        if let Some(reference) = &node.ref_id {
            self.refs.push((id, reference.clone()));
        }
        let role = role_word(&node.role);
        let name = control_name(node);
        let key = format!(
            "{}|{}|{}:{}",
            self.scope,
            labels.join(">"),
            role_word_text(role),
            name
        );
        let mut states = node.presentation.states.clone();
        states.sort();
        states.dedup();
        Control {
            id,
            stable: StableKey {
                key,
                ambiguous: false,
            },
            role,
            name,
            value: node.identity.value.clone(),
            state: ControlState {
                visible: is_shown(&states),
                states,
                options,
                actions: node.presentation.available_actions.clone(),
            },
            rebound: false,
        }
    }

    /// The menubar block: the top-level menu titles as controls, without their submenus.
    pub(crate) fn menubar(&mut self, node: &AccessibilityNode) -> Option<Block> {
        let name = node.identity.name.as_deref().unwrap_or_default();
        let path = format!("menubar/{}:{}#0", node.role, name);
        let claims = self.claims_focus(node);
        let Some(id) = self.claim_id(node, &path) else {
            if claims {
                self.focus_claimed = false;
            }
            return None;
        };
        if claims {
            self.set_focused(Some(id));
        }
        let paths = child_paths(node, &path);
        let mut items = Vec::new();
        for (child, child_path) in node.children.iter().zip(&paths) {
            let child_claims = self.claims_focus(child);
            if let Some(child_id) = self.claim_id(child, child_path) {
                if child_claims {
                    self.set_focused(Some(child_id));
                }
                items.push(Item::Control(self.control(child, child_id, &[], None)));
            } else if child_claims {
                self.focus_claimed = false;
            }
        }
        Some(Block {
            id,
            kind: BlockKind::Menu,
            label: None,
            items,
        })
    }
}
