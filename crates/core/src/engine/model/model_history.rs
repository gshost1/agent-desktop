use super::diff::diff;
use super::item_walk::item_id;
use crate::{AppModel, Change, ChangeSet, ChangesSince, NodeId};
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

    /// Net changes from the held `version` to the latest model, or `Gone` when `version` is no longer held.
    pub(crate) fn changes_since(&self, version: u64) -> ChangesSince {
        let Some(latest) = self.models.last() else {
            return ChangesSince::Gone;
        };
        let Some(held) = self.models.iter().find(|model| model.version == version) else {
            return ChangesSince::Gone;
        };
        let raw = diff(held, latest);
        let (records, overflow) = if raw.len() > MAX_RECORDS {
            (Vec::new(), true)
        } else {
            (raw, false)
        };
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
            let mut touched = HashSet::new();
            for record in diff(&pair[0], &pair[1]) {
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
