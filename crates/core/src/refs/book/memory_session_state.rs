use std::collections::{BTreeMap, VecDeque};

use super::ref_number::RefNumber;
use super::ref_owner::RefOwner;
use super::session_error::SessionError;
use super::session_state::SessionState;
use super::{MAX_NOTE_CHARS, MAX_NOTES};
use crate::contract::app_id::AppId;
use crate::contract::node_id::NodeId;

/// Session state for one process: tests, replays, and the in-process path before a persistent store exists.
#[derive(Debug, Default)]
pub struct MemorySessionState {
    last_number: u64,
    numbers: BTreeMap<(i32, NodeId), RefNumber>,
    owners: BTreeMap<RefNumber, RefOwner>,
    cursors: BTreeMap<i32, u64>,
    current_app: Option<AppId>,
    notes: VecDeque<String>,
}

impl MemorySessionState {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SessionState for MemorySessionState {
    fn number(&mut self, owner: &RefOwner) -> RefNumber {
        if let Some(number) = self.existing(owner) {
            return number;
        }
        self.last_number += 1;
        let number = RefNumber(self.last_number);
        self.numbers.insert((owner.app.pid, owner.id), number);
        self.owners.insert(number, owner.clone());
        number
    }

    fn existing(&self, owner: &RefOwner) -> Option<RefNumber> {
        self.numbers.get(&(owner.app.pid, owner.id)).copied()
    }

    fn owner(&self, number: RefNumber) -> Option<RefOwner> {
        self.owners.get(&number).cloned()
    }

    fn cursor(&self, app: &AppId) -> Option<u64> {
        self.cursors.get(&app.pid).copied()
    }

    fn set_cursor(&mut self, app: &AppId, version: u64) {
        self.cursors.insert(app.pid, version);
    }

    fn current_app(&self) -> Option<AppId> {
        self.current_app.clone()
    }

    fn set_current_app(&mut self, app: &AppId) {
        self.current_app = Some(app.clone());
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
        if self.notes.len() == MAX_NOTES {
            self.notes.pop_front();
        }
        self.notes.push_back(text.to_string());
        Ok(self.notes.len())
    }

    fn clear_notes(&mut self) {
        self.notes.clear();
    }

    fn commit(&mut self) -> Result<(), SessionError> {
        Ok(())
    }
}

#[cfg(test)]
#[path = "memory_session_state_tests.rs"]
mod tests;
