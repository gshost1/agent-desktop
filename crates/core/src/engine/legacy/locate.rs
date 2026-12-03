use super::{
    closest::closest,
    legacy_engine::refusal,
    locate_scope,
    locator_description::LocatorDescription,
    model_walk::{self, ModelNode},
    name_match::{normalize, rank, scope_rank},
};
use crate::locator::live_locator::ScanCandidate;
use crate::{AppModel, EngineError, EngineLocator, NodeId, RefusalCode, RoleWord, Target};
use std::collections::BTreeMap;

pub(super) fn resolve(
    model: &AppModel,
    descriptions: &BTreeMap<NodeId, LocatorDescription>,
    target: &Target,
) -> Result<NodeId, EngineError> {
    match target {
        Target::Id { id } if model_walk::contains(model, *id) => Ok(*id),
        Target::Id { .. } => Err(stale()),
        Target::Locate { locator } => one(candidates(model, descriptions, locator)?),
        Target::Block { label } => block(model, label),
    }
}

pub(super) fn stale() -> EngineError {
    refusal(RefusalCode::StaleRef, "Target is no longer available")
}

pub(super) fn window_hint(
    model: &AppModel,
    descriptions: &BTreeMap<NodeId, LocatorDescription>,
    target: &Target,
) -> Option<NodeId> {
    match target {
        Target::Id { id } => model_walk::window_of(model, *id),
        Target::Locate { locator } => locator_window_hint(model, descriptions, locator),
        Target::Block { label } if model.truncated.is_none() => block(model, label)
            .ok()
            .and_then(|id| model_walk::window_of(model, id)),
        Target::Block { .. } => None,
    }
}

pub(super) fn locator_window_hint(
    model: &AppModel,
    descriptions: &BTreeMap<NodeId, LocatorDescription>,
    locator: &EngineLocator,
) -> Option<NodeId> {
    let EngineLocator::Match { within, after, .. } = locator else {
        return None;
    };
    let anchor = within
        .as_ref()
        .or(after.as_ref())
        .and_then(|scope| locate_scope::resolve(model, scope).ok())
        .or_else(|| {
            if model.truncated.is_some() {
                return None;
            }
            match candidates(model, descriptions, locator).ok()?.as_slice() {
                [id] => Some(*id),
                _ => None,
            }
        })?;
    model_walk::window_of(model, anchor)
}

pub(super) fn ensure_supported(locator: &EngineLocator) -> Result<(), EngineError> {
    match locator {
        EngineLocator::Match { .. } => Ok(()),
        EngineLocator::MenuPath { .. } => Err(menu_unsupported()),
    }
}

pub(super) fn candidates(
    model: &AppModel,
    descriptions: &BTreeMap<NodeId, LocatorDescription>,
    locator: &EngineLocator,
) -> Result<Vec<NodeId>, EngineError> {
    let EngineLocator::Match {
        name,
        role,
        text,
        within,
        nth,
        after,
    } = locator
    else {
        return Err(menu_unsupported());
    };
    let name_query = name.as_deref().map(normalize);
    let text = text.as_deref().map(normalize);
    let within = within
        .as_ref()
        .map(|scope| locate_scope::resolve_within(model, scope))
        .transpose()?;
    let after = after
        .as_ref()
        .map(|scope| locate_scope::resolve(model, scope))
        .transpose()?;
    let role_word = role.as_deref().and_then(parse_role);
    let mut tiers: [Vec<NodeId>; 5] = Default::default();
    let mut labels = Vec::new();
    let mut past_anchor = after.is_none();
    model_walk::visit(model, |_, path, node| {
        let description = descriptions.get(&node.id());
        if let ModelNode::Control(control) = &node
            && description.is_none_or(|description| !description.supplies_name)
        {
            labels.push((control.id, control.name.as_str()));
        }
        if !past_anchor {
            past_anchor = after == Some(node.id());
            return;
        }
        if within.is_some_and(|scope| !path.contains(&scope))
            || after.is_some_and(|anchor| path.contains(&anchor))
        {
            return;
        }
        let candidate = match node {
            ModelNode::Control(_) => ScanCandidate::Control,
            ModelNode::Text(_) => ScanCandidate::Text,
            ModelNode::Block(_) => ScanCandidate::Other,
        };
        if !crate::locator::live_locator::admits_candidate(
            name.as_deref(),
            role.as_deref(),
            text.as_deref(),
            candidate,
        ) {
            return;
        }
        let control = match node {
            ModelNode::Control(control) => control,
            ModelNode::Text(item)
                if text
                    .as_ref()
                    .is_some_and(|text| scope_rank(&item.text, None, text).is_some()) =>
            {
                tiers[0].push(item.id);
                return;
            }
            _ => return,
        };
        if (role.is_some() && role_word != Some(control.role))
            || text.as_ref().is_some_and(|text| {
                scope_rank(&control.name, control.value.as_deref(), text).is_none()
            })
        {
            return;
        }
        let name = if description.is_some_and(|description| description.supplies_name) {
            ""
        } else {
            &control.name
        };
        if let Some(tier) = name_query.as_ref().map_or(Some(0), |query| {
            rank(name, description.map(|desc| desc.text.as_str()), query)
        }) {
            tiers[tier].push(control.id);
        }
    });
    if !past_anchor {
        return Err(stale());
    }
    let matches = tiers
        .into_iter()
        .find(|tier| !tier.is_empty())
        .ok_or_else(|| EngineError {
            candidates: closest(
                name_query
                    .as_deref()
                    .filter(|name| !name.is_empty())
                    .or(text.as_deref())
                    .unwrap_or_default(),
                &labels,
            ),
            ..refusal(RefusalCode::LocateNotFound, "Locator matched no targets")
        })?;
    if let Some(nth) = nth.or(after.map(|_| 1)) {
        return nth
            .checked_sub(1)
            .and_then(|index| matches.get(index as usize))
            .map(|id| vec![*id])
            .ok_or_else(|| {
                refusal(
                    RefusalCode::LocateNthOutOfRange,
                    "Locator index is out of range",
                )
            });
    }
    Ok(matches)
}

pub(super) fn ambiguous(candidates: Vec<NodeId>) -> EngineError {
    EngineError {
        candidates,
        ..refusal(
            RefusalCode::LocateAmbiguous,
            "Locator matched multiple targets",
        )
    }
}

fn one(candidates: Vec<NodeId>) -> Result<NodeId, EngineError> {
    match candidates.as_slice() {
        [] => Err(refusal(
            RefusalCode::LocateNotFound,
            "Locator matched no targets",
        )),
        [id] => Ok(*id),
        _ => Err(ambiguous(candidates)),
    }
}

fn block(model: &AppModel, label: &str) -> Result<NodeId, EngineError> {
    let mut ids = Vec::new();
    model_walk::visit(model, |_, _, node| {
        if let ModelNode::Block(block) = node
            && block.label.as_deref() == Some(label)
            && super::scroll_target::is_scrollable_block(&block.kind)
        {
            ids.push(block.id);
        }
    });
    match ids.as_slice() {
        [] => Err(refusal(
            RefusalCode::LocateNotFound,
            format!("No scrollable block is labelled {label:?}"),
        )),
        _ => one(ids),
    }
}

fn menu_unsupported() -> EngineError {
    refusal(
        RefusalCode::ActionNotSupported,
        "Menu path targets are not supported",
    )
}

pub(crate) fn parse_role(role: &str) -> Option<RoleWord> {
    serde_json::from_value(serde_json::Value::String(role.to_ascii_lowercase())).ok()
}

pub(crate) fn matches_text(name: &str, value: Option<&str>, folded: &str) -> bool {
    name.to_lowercase().contains(folded)
        || value.is_some_and(|value| value.to_lowercase().contains(folded))
}

#[cfg(test)]
#[path = "locate_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "locate_closest_tests.rs"]
mod closest_tests;

#[cfg(test)]
#[path = "tabref_locator_tests.rs"]
mod tabref_tests;
