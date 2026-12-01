use super::{
    legacy_engine::refusal,
    model_walk::{self, ModelNode},
};
use crate::{AppModel, EngineError, EngineLocator, NodeId, RefusalCode, RoleWord, Target};

pub(super) fn resolve(model: &AppModel, target: &Target) -> Result<NodeId, EngineError> {
    match target {
        Target::Id { id } if model_walk::contains(model, *id) => Ok(*id),
        Target::Id { .. } => Err(stale()),
        Target::Locate { locator } => locate(model, locator),
    }
}

pub(super) fn stale() -> EngineError {
    refusal(RefusalCode::StaleRef, "Target is no longer available")
}

pub(super) fn window_hint(model: &AppModel, target: &Target) -> Option<NodeId> {
    let anchor = match target {
        Target::Id { id } => Some(*id),
        Target::Locate {
            locator: EngineLocator::Match { within, .. },
        } => (*within).or_else(|| resolve(model, target).ok()),
        Target::Locate { .. } => None,
    }?;
    model_walk::window_of(model, anchor)
}

fn locate(model: &AppModel, locator: &EngineLocator) -> Result<NodeId, EngineError> {
    let EngineLocator::Match {
        name,
        role,
        text,
        within,
        nth,
        after,
    } = locator
    else {
        return Err(refusal(
            RefusalCode::ActionNotSupported,
            "Menu path targets are not supported",
        ));
    };
    let name_folded = name.as_ref().map(|name| name.to_lowercase());
    let text = text.as_ref().map(|text| text.to_lowercase());
    let role_word = role.as_deref().and_then(parse_role);
    let mut exact = Vec::new();
    let mut folded = Vec::new();
    let mut past_anchor = after.is_none();
    let mut scope_found = within.is_none();
    model_walk::visit(model, |_, path, node| {
        if let ModelNode::Block(block) = &node {
            scope_found |= *within == Some(block.id);
        }
        if !past_anchor {
            past_anchor = *after == Some(node.id());
            return;
        }
        if within.is_some_and(|scope| !path.contains(&scope)) {
            return;
        }
        let ModelNode::Control(control) = node else {
            return;
        };
        if (role.is_some() && role_word != Some(control.role))
            || text
                .as_ref()
                .is_some_and(|text| !matches_text(&control.name, control.value.as_deref(), text))
        {
            return;
        }
        if name.as_ref().is_none_or(|name| *name == control.name) {
            exact.push(control.id);
        } else if name_folded
            .as_ref()
            .is_some_and(|name| *name == control.name.to_lowercase())
        {
            folded.push(control.id);
        }
    });
    if !scope_found || !past_anchor {
        return Err(refusal(
            RefusalCode::ElementNotFound,
            "Locator scope or anchor was not found",
        ));
    }
    let candidates = if exact.is_empty() { folded } else { exact };
    if candidates.is_empty() {
        return Err(refusal(
            RefusalCode::ElementNotFound,
            "Locator matched no controls",
        ));
    }
    if let Some(nth) = nth {
        return nth
            .checked_sub(1)
            .and_then(|index| candidates.get(index as usize))
            .copied()
            .ok_or_else(|| {
                refusal(
                    RefusalCode::ElementNotFound,
                    "Locator index is out of range",
                )
            });
    }
    match candidates.as_slice() {
        [id] => Ok(*id),
        _ => Err(EngineError {
            candidates,
            ..refusal(
                RefusalCode::AmbiguousTarget,
                "Locator matched multiple controls",
            )
        }),
    }
}

pub(super) fn parse_role(role: &str) -> Option<RoleWord> {
    serde_json::from_value(serde_json::Value::String(role.to_ascii_lowercase())).ok()
}

pub(super) fn matches_text(name: &str, value: Option<&str>, folded: &str) -> bool {
    name.to_lowercase().contains(folded)
        || value.is_some_and(|value| value.to_lowercase().contains(folded))
}
