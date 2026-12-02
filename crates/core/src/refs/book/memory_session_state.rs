use std::collections::{BTreeMap, VecDeque};

use super::ref_number::RefNumber;
use super::ref_owner::RefOwner;
use super::session_error::SessionError;
use super::session_state::SessionState;
use super::{MAX_NOTE_CHARS, MAX_NOTES};
use crate::contract::app_id::AppId;
use crate::contract::app_model::AppModel;
use crate::contract::node_id::NodeId;

/// Session state for one process: tests, replays, and the in-process path before a persistent store exists. Changes
/// apply at once and `commit` only reports an exhausted counter; there is no rollback.
#[derive(Debug, Default)]
pub struct MemorySessionState {
    last_number: u64,
    numbers: BTreeMap<(i32, u64, NodeId), RefNumber>,
    owners: BTreeMap<RefNumber, (RefOwner, Option<String>)>,
    cursors: BTreeMap<(i32, u64), (Option<u64>, Option<AppModel>)>,
    current_app: Option<AppId>,
    notes: VecDeque<String>,
    exhausted: bool,
}

impl MemorySessionState {
    pub fn new() -> Self {
        Self::default()
    }

    #[cfg(test)]
    pub(crate) fn seed_cursor(&mut self, app: &AppId, version: u64) {
        self.cursors.entry((app.pid, app.started_ms)).or_default().0 = Some(version);
    }
}

impl SessionState for MemorySessionState {
    fn next_number(&self) -> RefNumber {
        RefNumber(self.last_number.checked_add(1).unwrap_or_default())
    }

    fn number(&mut self, owner: &RefOwner) -> RefNumber {
        if let Some(number) = self.existing(owner) {
            return number;
        }
        let number = self.next_number();
        if number.0 == 0 {
            self.exhausted = true;
            return number;
        }
        self.last_number = number.0;
        self.numbers
            .insert((owner.app.pid, owner.app.started_ms, owner.id), number);
        self.owners.insert(number, (owner.clone(), None));
        number
    }

    fn existing(&self, owner: &RefOwner) -> Option<RefNumber> {
        self.numbers
            .get(&(owner.app.pid, owner.app.started_ms, owner.id))
            .copied()
    }

    fn owner(&self, number: RefNumber) -> Option<RefOwner> {
        self.owners.get(&number).map(|(owner, _)| owner.clone())
    }

    fn ref_identity(&self, number: RefNumber) -> Option<String> {
        self.owners.get(&number)?.1.clone()
    }

    fn remember_ref_identity(&mut self, number: RefNumber, identity: String) {
        if let Some((_, entry)) = self.owners.get_mut(&number) {
            *entry = Some(identity);
        }
    }

    fn cursor(&self, app: &AppId) -> Option<u64> {
        self.cursors.get(&(app.pid, app.started_ms))?.0
    }

    fn record_view(&mut self, model: &AppModel) {
        self.cursors
            .entry((model.app.pid, model.app.started_ms))
            .or_default()
            .0 = Some(model.version);
        self.cursors
            .entry((model.app.pid, model.app.started_ms))
            .or_default()
            .1 = Some(model.clone());
    }

    fn model(&self, app: &AppId, version: u64) -> Option<AppModel> {
        self.cursors
            .get(&(app.pid, app.started_ms))?
            .1
            .as_ref()
            .filter(|model| model.version == version)
            .cloned()
    }

    fn latest_model(&self, app: &AppId) -> Option<AppModel> {
        self.cursors.get(&(app.pid, app.started_ms))?.1.clone()
    }

    fn current_app(&self) -> Option<AppId> {
        self.current_app.clone()
    }

    fn set_current_app(&mut self, app: &AppId) {
        self.current_app = Some(app.clone());
    }

    fn clear_current_app(&mut self) {
        self.current_app = None;
    }

    fn notes(&self) -> Vec<String> {
        self.notes.iter().cloned().collect()
    }

    fn add_note(&mut self, text: &str) -> Result<usize, SessionError> {
        if text.chars().count() > MAX_NOTE_CHARS {
            return Err(SessionError::NoteTooLong {
                max: MAX_NOTE_CHARS,
            });
        }
        while self.notes.len() >= MAX_NOTES {
            self.notes.pop_front();
        }
        self.notes.push_back(text.to_string());
        Ok(self.notes.len())
    }

    fn clear_notes(&mut self) {
        self.notes.clear();
    }

    fn commit(&mut self) -> Result<(), SessionError> {
        if self.exhausted {
            return Err(SessionError::Storage {
                message: "ref counter exhausted".into(),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "memory_session_state_tests.rs"]
mod tests;
