use super::applier::Applier;
use super::apply_error::ApplyError;
use super::check_order::check_order;
use crate::{AppModel, Change, NodeId};
use std::collections::HashSet;

fn net_slot(record: &Change) -> Option<(NodeId, &'static str)> {
    match record {
        Change::Moved { id, .. } => Some((*id, "moved")),
        Change::Text { id, .. } => Some((*id, "text")),
        Change::Value { id, .. } => Some((*id, "value")),
        Change::States { id, .. } => Some((*id, "states")),
        Change::Replaced { id, .. } => Some((*id, "replaced")),
        _ => None,
    }
}

fn excluded_by_replace(slot: &str) -> bool {
    matches!(slot, "text" | "value" | "states")
}

fn net_violation(
    seen: &HashSet<(NodeId, &'static str)>,
    id: NodeId,
    slot: &'static str,
) -> Option<String> {
    if seen.contains(&(id, slot)) {
        return Some(format!("a second {slot} record for {}", id.0));
    }
    let clashes = if slot == "replaced" {
        ["text", "value", "states"]
            .iter()
            .any(|other| seen.contains(&(id, *other)))
    } else {
        excluded_by_replace(slot) && seen.contains(&(id, "replaced"))
    };
    clashes.then(|| format!("{} has both a replaced and a {slot} record", id.0))
}

/// Checks the net rule: per id at most one each of `Moved`, `Text`, `Value`, `States` and `Replaced`, and a
/// `Replaced` never beside a `Text`, `Value` or `States` for the same id.
pub(crate) fn check_net(records: &[Change]) -> Result<(), ApplyError> {
    let mut seen = HashSet::new();
    for (index, record) in records.iter().enumerate() {
        let Some((id, slot)) = net_slot(record) else {
            continue;
        };
        if let Some(message) = net_violation(&seen, id, slot) {
            return Err(ApplyError { index, message });
        }
        seen.insert((id, slot));
    }
    Ok(())
}

/// Applies `records` in order to a copy of `model` and stamps it `to`. A record that names an id the model does
/// not hold, or whose old value does not match, is an error carrying that record's index.
pub(crate) fn apply(model: &AppModel, records: &[Change], to: u64) -> Result<AppModel, ApplyError> {
    check_order(model, records)?;
    let mut applier = Applier::new(model.clone(), records);
    for (index, record) in records.iter().enumerate() {
        applier
            .apply_record(record)
            .map_err(|message| ApplyError { index, message })?;
    }
    let mut model = applier.model;
    model.version = to;
    Ok(model)
}

#[cfg(test)]
#[path = "apply_tests.rs"]
mod tests;
