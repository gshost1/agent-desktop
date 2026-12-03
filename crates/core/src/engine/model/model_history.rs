use super::diff::diff;
use super::item_walk::item_id;
use super::model_index::ModelIndex;
use crate::{AppModel, Change, ChangeSet, ChangesSince, Item, NodeId};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

const MAX_MODELS: usize = 8;
const MAX_RECORDS: usize = 2_000;

/// Rolling history of the last 8 projected models for one app, answering `changes_since` and churn queries.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ModelHistory {
    models: Vec<AppModel>,
}

fn touched_id(record: &Change) -> Option<NodeId> {
    match record {
        Change::Added { item, .. } => Some(item_id(item)),
        Change::Removed { id, .. }
        | Change::Replaced { id, .. }
        | Change::BlockMeta { id, .. }
        | Change::WindowMeta { id, .. }
        | Change::Text { id, .. }
        | Change::Value { id, .. }
        | Change::States { id, .. }
        | Change::Moved { id, .. }
        | Change::WindowClosed { id }
        | Change::MenuClosed { id } => Some(*id),
        Change::Title { window, .. } => Some(*window),
        Change::WindowOpened { window } => Some(window.id),
        Change::MenuOpened { menu } => Some(menu.id),
        Change::Truncated { .. } | Change::Focus { .. } => None,
    }
}

fn is_rebound_only_replaced(old_index: &ModelIndex<'_>, record: &Change) -> bool {
    let Change::Replaced {
        id,
        item: Item::Control(new_control),
    } = record
    else {
        return false;
    };
    let Some(slot) = old_index.slots.get(id) else {
        return false;
    };
    let Item::Control(old_control) = slot.item else {
        return false;
    };
    old_control.role == new_control.role
        && old_control.name == new_control.name
        && old_control.value == new_control.value
        && old_control.state == new_control.state
        && old_control.stable == new_control.stable
        && old_control.rebound != new_control.rebound
}

fn collect_item_ids(items: &[Item], out: &mut HashSet<NodeId>) {
    for item in items {
        out.insert(item_id(item));
        if let Item::Block(block) = item {
            collect_item_ids(&block.items, out);
        }
    }
}

pub(crate) fn cap_records(records: Vec<Change>) -> (Vec<Change>, bool) {
    if records.len() > MAX_RECORDS {
        (Vec::new(), true)
    } else {
        (records, false)
    }
}

impl ModelHistory {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Appends a new model snapshot, replacing an existing entry with the same version and dropping the oldest past 8.
    pub(crate) fn push(&mut self, model: AppModel) {
        if let Some(slot) = self
            .models
            .iter_mut()
            .find(|held| held.version == model.version)
        {
            *slot = model;
            return;
        }
        self.models.push(model);
        if self.models.len() > MAX_MODELS {
            let excess = self.models.len() - MAX_MODELS;
            self.models.drain(..excess);
        }
    }

    pub(crate) fn latest(&self) -> Option<&AppModel> {
        self.models.last()
    }

    /// Every `NodeId` referenced anywhere in any currently held model of this history.
    pub(crate) fn held_ids(&self) -> HashSet<NodeId> {
        let mut ids = HashSet::new();
        for model in &self.models {
            if let Some(focused) = model.focused {
                ids.insert(focused);
            }
            for window in &model.windows {
                ids.insert(window.id);
                ids.insert(window.body.id);
                collect_item_ids(&window.body.items, &mut ids);
            }
            if let Some(menubar) = &model.menubar {
                ids.insert(menubar.id);
                collect_item_ids(&menubar.items, &mut ids);
            }
        }
        ids
    }

    /// Net changes from the held `version` to the latest model, or `Gone` when `version` is no longer held.
    pub(crate) fn changes_since(&self, version: u64) -> ChangesSince {
        let Some(latest) = self.models.last() else {
            return ChangesSince::Gone;
        };
        let Some(held) = self.models.iter().find(|model| model.version == version) else {
            return ChangesSince::Gone;
        };
        let (records, overflow) = cap_records(diff(held, latest));
        ChangesSince::Changes(ChangeSet {
            from: held.version,
            to: latest.version,
            records,
            churn: self.churn(),
            overflow,
        })
    }

    fn churn(&self) -> Vec<NodeId> {
        let mut counts: HashMap<NodeId, usize> = HashMap::new();
        for pair in self.models.windows(2) {
            let old_index = ModelIndex::build(&pair[0]);
            let mut touched = HashSet::new();
            for record in diff(&pair[0], &pair[1]) {
                if is_rebound_only_replaced(&old_index, &record) {
                    continue;
                }
                if let Some(id) = touched_id(&record) {
                    touched.insert(id);
                }
            }
            for id in touched {
                *counts.entry(id).or_insert(0) += 1;
            }
        }
        let mut churn: Vec<NodeId> = counts
            .into_iter()
            .filter_map(|(id, count)| (count >= 2).then_some(id))
            .collect();
        churn.sort();
        churn
    }
}

#[cfg(test)]
#[path = "model_history_tests.rs"]
mod tests;
