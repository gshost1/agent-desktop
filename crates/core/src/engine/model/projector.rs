use super::block_kind_for::{
    block_kind_for, is_container_role, is_elidable, is_interactive_container_role,
};
use super::item_walk::item_id;
use super::node_text::{control_name, is_shown, leaf_text, option_names, own_label, shown_value};
use super::role_word::{role_word, role_word_text};
use crate::actions::capability::{RIGHT_CLICK, SCROLL, SCROLL_TO, SET_FOCUS};
use crate::tree::roles::is_interactive_role;
use crate::tree::state::{FOCUSED, has_state};
use crate::{
    AccessibilityNode, AdapterError, Block, BlockKind, Control, ControlState, IdAssigner, Item,
    NodeId, NodeKey, Role, StableKey, TextItem,
};
use std::collections::{HashMap, HashSet};

type ProjectedBindings = Vec<(NodeId, String)>;

/// Walks one app's accessibility trees and builds elided items, handing out unique ids through the assigner.
pub(crate) struct Projector<'a> {
    pid: i32,
    ids: &'a mut dyn IdAssigner,
    refs: Vec<(NodeId, String)>,
    descriptions: Vec<(NodeId, String)>,
    focused: Option<Option<NodeId>>,
    scope: String,
    seen_ids: HashSet<NodeId>,
}

/// Escapes path segment delimiters so names containing `/`, `#`, `:` or `%` cannot collide.
pub(crate) fn escape_segment(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '%' => escaped.push_str("%25"),
            '/' => escaped.push_str("%2F"),
            '#' => escaped.push_str("%23"),
            ':' => escaped.push_str("%3A"),
            other => escaped.push(other),
        }
    }
    escaped
}

fn is_control(node: &AccessibilityNode) -> bool {
    node.ref_id.is_some() || is_interactive_role(&node.role)
}

/// A scroll bar and its value indicator are how the platform draws a scroll area's position. Scrolling goes
/// through the area, so the bar is no target for an agent and is left out of the model with everything in it.
pub(crate) fn is_scroll_bar(node: &AccessibilityNode) -> bool {
    Role::from_token(&node.role) == Role::ScrollBar
}

fn has_interactive_descendant(node: &AccessibilityNode) -> bool {
    node.children.iter().any(|child| {
        !is_scroll_bar(child) && (is_control(child) || has_interactive_descendant(child))
    })
}

fn has_unread_rows(node: &AccessibilityNode) -> bool {
    node.children_count
        .is_some_and(|total| usize::try_from(total).unwrap_or(usize::MAX) > node.children.len())
}

/// Actions a container carries without being something to operate: scrolling it, focusing it, its context menu.
const CONTAINER_ONLY_ACTIONS: &[&str] = &[SCROLL, SCROLL_TO, SET_FOCUS, RIGHT_CLICK];

/// A structural container (a scroll area, a group, a table of text) that carries a ref only because it scrolls
/// still holds content: it projects as a Block that keeps its ref, so its text survives. One with an action of
/// its own (a clickable group) stays a control, so locators still find it.
fn is_ref_bearing_structure(node: &AccessibilityNode) -> bool {
    !node.children.is_empty()
        && node
            .presentation
            .available_actions
            .iter()
            .all(|action| CONTAINER_ONLY_ACTIONS.contains(&action.as_str()))
        && !is_interactive_role(&node.role)
        && is_container_role(&node.role)
        && block_kind_for(&node.role) != BlockKind::Row
}

fn projects_as_container(node: &AccessibilityNode) -> bool {
    !is_control(node)
        || is_ref_bearing_structure(node)
        || (is_interactive_container_role(&node.role)
            && (has_interactive_descendant(node) || has_unread_rows(node)))
}

fn rows_below_for(kind: &BlockKind, node: &AccessibilityNode) -> Option<u32> {
    if !matches!(
        kind,
        BlockKind::List | BlockKind::Table | BlockKind::Outline
    ) {
        return None;
    }
    let total = node.children_count?;
    let read = u32::try_from(node.children.len()).unwrap_or(u32::MAX);
    total.checked_sub(read).filter(|&remaining| remaining > 0)
}

fn segment(
    node: &AccessibilityNode,
    name: &str,
    counts: &mut HashMap<(String, String), usize>,
) -> String {
    let slot = counts
        .entry((node.role.clone(), name.to_string()))
        .or_insert(0);
    let segment = format!(
        "{}:{}#{}",
        escape_segment(&node.role),
        escape_segment(name),
        slot
    );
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
            descriptions: Vec::new(),
            focused: None,
            scope: String::new(),
            seen_ids: HashSet::new(),
        }
    }

    /// Sets the `{app}|{window kind}:{window key}` prefix of the stable keys built next.
    pub(crate) fn set_scope(&mut self, scope: String) {
        self.scope = scope;
    }

    pub(crate) fn finish(self) -> (ProjectedBindings, ProjectedBindings, Option<NodeId>) {
        (self.refs, self.descriptions, self.focused.flatten())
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

    /// Claims a unique id for `node` in this pass, minting a disambiguated id if the primary one was already claimed.
    pub(crate) fn claim_id(
        &mut self,
        node: &AccessibilityNode,
        path: &str,
    ) -> Result<NodeId, AdapterError> {
        let primary = self.ids.assign(&self.key(node, path))?;
        if self.seen_ids.insert(primary) {
            return Ok(primary);
        }
        let mut attempt = 1usize;
        loop {
            let fallback = NodeKey::Path {
                pid: self.pid,
                path: format!("{path}#dup{attempt}"),
            };
            let id = self.ids.assign(&fallback)?;
            if self.seen_ids.insert(id) {
                return Ok(id);
            }
            attempt += 1;
        }
    }

    /// Claims focus for `node` when it is the first focused node in document order.
    pub(crate) fn claims_focus(&mut self, node: &AccessibilityNode) -> bool {
        let claims = self.focused.is_none() && has_state(&node.presentation.states, FOCUSED);
        if claims {
            self.focused = Some(None);
        }
        claims
    }

    pub(crate) fn set_focused(&mut self, id: Option<NodeId>) {
        self.focused = Some(id);
    }

    /// Projects one node to zero, one or (for a control with controls inside) several items.
    pub(crate) fn visit(
        &mut self,
        node: &AccessibilityNode,
        path: &str,
        labels: &mut Vec<String>,
    ) -> Result<Vec<Item>, AdapterError> {
        if is_scroll_bar(node) {
            return Ok(Vec::new());
        }
        let claims = self.claims_focus(node);
        let items = if projects_as_container(node) {
            self.visit_container(node, path, labels)?
        } else {
            self.visit_control(node, path, labels)?
        };
        if claims {
            if let Some(first) = items.first() {
                self.focused = Some(Some(item_id(first)));
            } else {
                self.focused = None;
            }
        }
        Ok(items)
    }

    pub(crate) fn visit_children(
        &mut self,
        node: &AccessibilityNode,
        path: &str,
        labels: &mut Vec<String>,
    ) -> Result<Vec<Item>, AdapterError> {
        let paths = child_paths(node, path);
        let mut items = Vec::new();
        for (child, child_path) in node.children.iter().zip(&paths) {
            items.extend(self.visit(child, child_path, labels)?);
        }
        Ok(items)
    }

    fn visit_container(
        &mut self,
        node: &AccessibilityNode,
        path: &str,
        labels: &mut Vec<String>,
    ) -> Result<Vec<Item>, AdapterError> {
        let label = own_label(node).map(str::to_string);
        if let Some(label) = &label {
            labels.push(label.clone());
        }
        let items = self.visit_children(node, path, labels)?;
        if label.is_some() {
            labels.pop();
        }
        let kind = block_kind_for(&node.role);
        let rows_below = rows_below_for(&kind, node);
        if items.is_empty() && rows_below.is_none() && is_control(node) {
            return self.visit_control(node, path, labels);
        }
        if items.is_empty() {
            if (label.is_some() && is_container_role(&node.role)) || rows_below.is_some() {
                let id = self.claim_id(node, path)?;
                if let Some(reference) = &node.ref_id {
                    self.refs.push((id, reference.clone()));
                }
                return Ok(vec![Item::Block(Block {
                    id,
                    kind,
                    label,
                    items,
                    rows_below,
                })]);
            }
            return match leaf_text(node) {
                Some(text) => {
                    let id = self.claim_id(node, path)?;
                    Ok(vec![Item::Text(TextItem { id, text })])
                }
                None => Ok(Vec::new()),
            };
        }
        if is_elidable(&kind)
            && label.is_none()
            && node.ref_id.is_none()
            && node.presentation.available_actions.is_empty()
            && items.len() == 1
        {
            return Ok(items);
        }
        let id = self.claim_id(node, path)?;
        if let Some(reference) = &node.ref_id {
            self.refs.push((id, reference.clone()));
        }
        Ok(vec![Item::Block(Block {
            id,
            kind,
            label,
            items,
            rows_below,
        })])
    }

    /// Builds the control for `node`, recording its snapshot ref and non-empty accessible description against `id`.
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
        if let Some(description) = node
            .identity
            .description
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
        {
            self.descriptions.push((id, description.to_string()));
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
            value: shown_value(node).map(str::to_string),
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
    pub(crate) fn menubar(&mut self, node: &AccessibilityNode) -> Result<Block, AdapterError> {
        let name = node.identity.name.as_deref().unwrap_or_default();
        let path = format!(
            "menubar/{}:{}#0",
            escape_segment(&node.role),
            escape_segment(name)
        );
        let claims = self.claims_focus(node);
        let id = self.claim_id(node, &path)?;
        if claims {
            self.set_focused(Some(id));
        }
        let paths = child_paths(node, &path);
        let mut items = Vec::new();
        for (child, child_path) in node.children.iter().zip(&paths) {
            let child_claims = self.claims_focus(child);
            let child_id = self.claim_id(child, child_path)?;
            if child_claims {
                self.set_focused(Some(child_id));
            }
            items.push(Item::Control(self.control(child, child_id, &[], None)));
        }
        Ok(Block {
            id,
            kind: BlockKind::Menu,
            label: None,
            items,
            rows_below: None,
        })
    }
}

#[path = "projector_held.rs"]
mod held;

#[cfg(test)]
#[path = "projector_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "projector_scroll_bar_tests.rs"]
mod scroll_bar_tests;
