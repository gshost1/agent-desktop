use super::{
    legacy_engine::refusal,
    model_walk::{self, ModelNode},
    name_match::{normalize, scope_rank},
};
use crate::{Anchor, AppModel, EngineError, NodeId, RefusalCode};

pub(super) fn resolve_within(model: &AppModel, scope: &Anchor) -> Result<NodeId, EngineError> {
    let id = resolve(model, scope)?;
    let mut block = None;
    let mut found = false;
    model_walk::visit(model, |_, path, node| {
        if node.id() == id {
            found = true;
            block = match node {
                ModelNode::Block(_) => Some(id),
                _ if matches!(scope, Anchor::Text { .. }) => path.last().copied(),
                _ => None,
            };
        }
    });
    if !found {
        return Err(super::locate::stale());
    }
    block.ok_or_else(|| {
        refusal(
            RefusalCode::LocateScopeNotFound,
            "Locator scope was not found",
        )
    })
}

pub(super) fn resolve(model: &AppModel, scope: &Anchor) -> Result<NodeId, EngineError> {
    match scope {
        Anchor::Id { id } => Ok(*id),
        Anchor::Text { text } => anchor(model, text),
    }
}

pub(super) fn anchor(model: &AppModel, text: &str) -> Result<NodeId, EngineError> {
    let query = normalize(text);
    let mut best = u8::MAX;
    let mut candidates: Vec<(NodeId, Option<NodeId>)> = Vec::new();
    let mut block_labels = std::collections::BTreeMap::new();
    model_walk::visit(model, |_, path, node| {
        if let ModelNode::Block(block) = node {
            block_labels.insert(block.id, block.label.as_deref().unwrap_or_default());
        }
        let (name, value) = match &node {
            ModelNode::Block(block) => (block.label.as_deref().unwrap_or_default(), None),
            ModelNode::Control(control) => (control.name.as_str(), control.value.as_deref()),
            ModelNode::Text(item) => (item.text.as_str(), None),
        };
        if let Some(rank) = scope_rank(name, value, &query)
            && rank <= best
        {
            if rank < best {
                best = rank;
                candidates.clear();
            }
            let label_parent = match &node {
                ModelNode::Text(item) => path.last().copied().filter(|parent| {
                    block_labels
                        .get(parent)
                        .is_some_and(|label| normalize(label) == normalize(&item.text))
                }),
                _ => None,
            };
            candidates.push((node.id(), label_parent));
        }
    });
    let matched: std::collections::BTreeSet<_> = candidates.iter().map(|(id, _)| *id).collect();
    let candidates: Vec<_> = candidates
        .into_iter()
        .filter(|(_, parent)| parent.is_none_or(|parent| !matched.contains(&parent)))
        .map(|(id, _)| id)
        .collect();
    match candidates.as_slice() {
        [id] => Ok(*id),
        [] => Err(refusal(
            RefusalCode::LocateScopeNotFound,
            format!("Locator scope text {text:?} was not found"),
        )),
        _ => Err(EngineError {
            candidates,
            ..refusal(
                RefusalCode::LocateAmbiguous,
                format!("Locator scope text {text:?} matched multiple anchors"),
            )
        }),
    }
}

#[cfg(test)]
#[path = "locate_scope_tests.rs"]
mod tests;
