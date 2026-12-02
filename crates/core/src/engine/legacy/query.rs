use super::{
    legacy_engine::refusal,
    locate, locate_read,
    model_walk::{self, ModelNode},
};
use crate::actions::capability::{EXPAND, contains};
use crate::tree::state::{EXPANDED, has_state};
use crate::{AppModel, BlockKind, Control, EngineError, NodeId, RefusalCode, RoleWord, SearchHit};
use std::collections::HashMap;

pub(super) fn search(model: &AppModel, text: &str, role: Option<&str>) -> Vec<SearchHit> {
    let folded = text.to_lowercase();
    let role_word = role.and_then(locate::parse_role);
    let mut hits = Vec::new();
    let mut previous_expander = None;
    let mut held_owners = HashMap::new();
    model_walk::visit(model, |window, path, node| {
        let parent = path.last().copied();
        let expander = previous_expander
            .take()
            .and_then(|(block, id)| (parent == Some(block)).then_some(id));
        if let ModelNode::Block(block) = node
            && let BlockKind::Held { owner } = block.kind
        {
            held_owners.insert(block.id, owner);
        }
        if let ModelNode::Control(control) = &node
            && let Some(parent) = parent
            && collapsed_expander(control)
        {
            previous_expander = Some((parent, control.id));
        }
        let on_screen = window
            .and_then(|id| model.windows.iter().find(|window| window.id == id))
            .is_none_or(|window| window.on_screen);
        let (text, visible) = match node {
            ModelNode::Text(text)
                if role.is_none() && locate::matches_text(&text.text, None, &folded) =>
            {
                (text.text.clone(), on_screen)
            }
            ModelNode::Control(control)
                if (role.is_none() || role_word == Some(control.role))
                    && locate::matches_text(&control.name, control.value.as_deref(), &folded) =>
            {
                (control_line(control), control.state.visible)
            }
            _ => return,
        };
        hits.push(SearchHit {
            id: Some(node.id()),
            text,
            visible,
            path: path.to_vec(),
            expander: if !visible && on_screen && matches!(node, ModelNode::Control(_)) {
                expander.or_else(|| {
                    path.iter()
                        .rev()
                        .find_map(|id| held_owners.get(id).copied())
                })
            } else {
                None
            },
        });
    });
    hits
}

fn collapsed_expander(control: &Control) -> bool {
    control.state.visible
        && matches!(control.role, RoleWord::Disclosure | RoleWord::Row)
        && contains(&control.state.actions, EXPAND)
        && !has_state(&control.state.states, EXPANDED)
}

pub(super) fn read(model: &AppModel, scope: Option<NodeId>) -> Result<String, EngineError> {
    let mut lines = Vec::new();
    let mut found = scope.is_none();
    let mut held_scope = None;
    model_walk::visit(model, |_, path, node| {
        found |= scope == Some(node.id());
        if let ModelNode::Block(block) = node
            && let BlockKind::Held { owner } = block.kind
            && scope == Some(owner)
        {
            held_scope = Some(block.id);
        }
        if let Some(id) = scope
            && node.id() != id
            && !path.contains(&id)
            && !held_scope.is_some_and(|held| path.contains(&held))
        {
            return;
        }
        match node {
            ModelNode::Text(text) => lines.push(text.text.clone()),
            ModelNode::Control(control) => lines.push(control_line(control)),
            ModelNode::Block(_) => {}
        }
    });
    if !found {
        if model.truncated.is_some() {
            return Err(locate_read::incomplete_evidence(model));
        }
        return Err(refusal(
            RefusalCode::StaleRef,
            "Read scope is no longer available",
        ));
    }
    Ok(lines.join("\n"))
}

fn control_line(control: &Control) -> String {
    control.value.as_ref().map_or_else(
        || control.name.clone(),
        |value| format!("{}: {}", control.name, value),
    )
}

#[cfg(test)]
#[path = "query_tests.rs"]
mod tests;
