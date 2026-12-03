use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fmt::Display;
use std::path::{Path, PathBuf};

use self::cursor_entry::CursorEntry;
use self::session_data::SessionData;
use super::ref_number::RefNumber;
use super::ref_owner::RefOwner;
use super::session_error::SessionError;
use super::session_state::SessionState;
use super::{MAX_NOTE_CHARS, MAX_NOTES};
use crate::Deadline;
use crate::contract::app_id::AppId;
use crate::contract::app_model::AppModel;
use crate::contract::node_id::NodeId;
use crate::storage::file_lock::FileLock;
use crate::storage::private_file::{read_private_bounded, write_atomic};

pub(crate) mod cursor_entry;
pub(crate) mod session_data;

const MAX_OWNERS: usize = 50_000;
const MAX_STATE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_COMMIT_BYTES: usize = 8 * 1024 * 1024;
const NULL_JSON_BYTES: usize = 4;
const MAX_CURSORS: usize = 256;
const WINDOWS_RESERVED_NAMES: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// A session whose lock is held from open until drop. Changes to its state file
/// are made only by [`SessionState::commit`].
pub struct DiskSessionState {
    path: PathBuf,
    _lock: FileLock,
    data: SessionData,
    numbers: BTreeMap<(i32, u64, NodeId), RefNumber>,
    allocation_exhausted: bool,
}

impl DiskSessionState {
    /// Uses the caller's session choice, then `DESKREF_SESSION`, then `default`.
    /// The root is `DESKREF_HOME` when it is an absolute path, otherwise `~/.deskref`.
    pub fn open_configured(
        session: Option<&str>,
        deadline: Deadline,
    ) -> Result<Self, SessionError> {
        let root = crate::refs::book::deskref_root::deskref_root().ok_or_else(|| {
            SessionError::Storage {
                message: "no home directory; set DESKREF_HOME to a session storage root".into(),
            }
        })?;
        let configured = std::env::var_os("DESKREF_SESSION");
        Self::open(
            &root,
            select_session(session, configured.as_deref())?,
            deadline,
        )
    }

    /// Opens and locks one session under an explicit root.
    pub fn open(root: &Path, session: &str, deadline: Deadline) -> Result<Self, SessionError> {
        if !is_valid_session_id(session) {
            return Err(invalid_session_id(session));
        }
        let directory = root.join("sessions").join(session);
        let new_session = !directory.exists();
        let lock_path = directory.join("lock");
        let lock =
            FileLock::acquire(&lock_path, deadline, "deskref session lock").map_err(|error| {
                if deadline.is_expired() {
                    SessionError::Busy {
                        lock: lock_path.display().to_string(),
                    }
                } else {
                    storage_error("lock", &lock_path, error)
                }
            })?;
        if new_session {
            sync_new_directories(root);
        }
        let path = directory.join("state.json");
        let data = match read_private_bounded(&path, MAX_STATE_BYTES) {
            Ok(bytes) => SessionData::parse(&bytes, &path)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => SessionData::default(),
            Err(error) => return Err(storage_error("read", &path, error)),
        };
        let numbers = data.index_owners(&path)?;
        Ok(Self {
            path,
            _lock: lock,
            data,
            numbers,
            allocation_exhausted: false,
        })
    }
}

impl SessionState for DiskSessionState {
    fn next_number(&self) -> RefNumber {
        RefNumber(self.data.last_number.checked_add(1).unwrap_or_default())
    }

    fn number(&mut self, owner: &RefOwner) -> RefNumber {
        if let Some(number) = self.existing(owner) {
            return number;
        }
        let number = self.next_number();
        if number.0 == 0 {
            self.allocation_exhausted = true;
            return number;
        }
        self.data.last_number = number.0;
        self.data.owners.push_back((number, owner.clone()));
        self.numbers
            .insert((owner.app.pid, owner.app.started_ms, owner.id), number);
        if self.data.owners.len() > MAX_OWNERS
            && let Some((previous, evicted)) = self.data.owners.pop_front()
        {
            self.numbers
                .remove(&(evicted.app.pid, evicted.app.started_ms, evicted.id));
            self.data.identities.remove(&previous);
        }
        number
    }

    fn existing(&self, owner: &RefOwner) -> Option<RefNumber> {
        self.numbers
            .get(&(owner.app.pid, owner.app.started_ms, owner.id))
            .copied()
    }

    fn owner(&self, number: RefNumber) -> Option<RefOwner> {
        let owners = &self.data.owners;
        let index = owners.binary_search_by_key(&number, |entry| entry.0).ok()?;
        owners.get(index).map(|entry| entry.1.clone())
    }

    fn ref_identity(&self, number: RefNumber) -> Option<String> {
        self.data.identities.get(&number).cloned()
    }

    fn remember_ref_identity(&mut self, number: RefNumber, identity: String) {
        if self
            .data
            .owners
            .binary_search_by_key(&number, |entry| entry.0)
            .is_ok()
        {
            self.data.identities.insert(number, identity);
        }
    }

    fn cursor(&self, app: &AppId) -> Option<u64> {
        self.data
            .cursors
            .iter()
            .find(|entry| entry.matches(app.pid, app.started_ms))
            .and_then(CursorEntry::cursor)
    }

    fn record_view(&mut self, model: &AppModel) {
        let existing = self
            .data
            .cursors
            .iter()
            .position(|entry| entry.matches(model.app.pid, model.app.started_ms));
        if let Some(mut entry) = existing.and_then(|index| self.data.cursors.remove(index)) {
            entry.record_view(model);
            self.data.cursors.push_back(entry);
        } else {
            let mut entry = CursorEntry::new(model.app.pid, model.app.started_ms);
            entry.record_view(model);
            self.data.cursors.push_back(entry);
        }
        while self.data.cursors.len() > MAX_CURSORS {
            self.data.cursors.pop_front();
        }
    }

    fn model(&self, app: &AppId, version: u64) -> Option<AppModel> {
        self.data
            .cursors
            .iter()
            .find(|entry| entry.matches(app.pid, app.started_ms))
            .and_then(|entry| entry.model(version))
            .cloned()
    }

    fn latest_model(&self, app: &AppId) -> Option<AppModel> {
        self.data
            .cursors
            .iter()
            .find(|entry| entry.matches(app.pid, app.started_ms))
            .and_then(|entry| match entry {
                CursorEntry::Version3(_) => None,
                CursorEntry::Version4(parts) => parts.3.as_ref(),
            })
            .cloned()
    }

    fn current_app(&self) -> Option<AppId> {
        self.data.current_app.clone()
    }

    fn set_current_app(&mut self, app: &AppId) {
        self.data.current_app = Some(app.clone());
    }

    fn clear_current_app(&mut self) {
        self.data.current_app = None;
    }

    fn notes(&self) -> Vec<String> {
        self.data.notes.iter().cloned().collect()
    }

    fn add_note(&mut self, text: &str) -> Result<usize, SessionError> {
        if text.chars().count() > MAX_NOTE_CHARS {
            return Err(SessionError::NoteTooLong {
                max: MAX_NOTE_CHARS,
            });
        }
        while self.data.notes.len() >= MAX_NOTES {
            self.data.notes.pop_front();
        }
        self.data.notes.push_back(text.to_string());
        Ok(self.data.notes.len())
    }

    fn clear_notes(&mut self) {
        self.data.notes.clear();
    }

    fn commit(&mut self) -> Result<(), SessionError> {
        if self.allocation_exhausted {
            return Err(storage_error("write", &self.path, "ref counter exhausted"));
        }
        let mut bytes = serde_json::to_vec(&self.data)
            .map_err(|error| storage_error("encode", &self.path, error))?;
        if bytes.len() > MAX_COMMIT_BYTES {
            self.drop_models_within_budget(bytes.len())?;
            bytes = serde_json::to_vec(&self.data)
                .map_err(|error| storage_error("encode", &self.path, error))?;
        }
        if bytes.len() > MAX_COMMIT_BYTES {
            return Err(storage_error(
                "write",
                &self.path,
                format!("session state exceeds {MAX_COMMIT_BYTES} bytes without stored models"),
            ));
        }
        write_atomic(&self.path, &bytes).map_err(|error| storage_error("write", &self.path, error))
    }
}

impl DiskSessionState {
    fn drop_models_within_budget(&mut self, total: usize) -> Result<(), SessionError> {
        let mut total = total;
        for entry in &mut self.data.cursors {
            if total <= MAX_COMMIT_BYTES {
                return Ok(());
            }
            if let Some(model_len) = entry
                .stored_model_len()
                .map_err(|error| storage_error("encode", &self.path, error))?
            {
                entry.drop_model();
                total = total.saturating_sub(model_len.saturating_sub(NULL_JSON_BYTES));
            }
        }
        Ok(())
    }
}

fn select_session<'a>(
    explicit: Option<&'a str>,
    configured: Option<&'a OsStr>,
) -> Result<&'a str, SessionError> {
    match (explicit, configured) {
        (Some(session), _) => Ok(session),
        (None, Some(session)) => session
            .to_str()
            .ok_or_else(|| invalid_session_id(&session.to_string_lossy())),
        (None, None) => Ok("default"),
    }
}

/// Lowercase only: on a case-insensitive volume `Work` and `work` would share one folder.
fn is_valid_session_id(session: &str) -> bool {
    !session.is_empty()
        && session.len() <= 64
        && session.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-')
        })
        && !WINDOWS_RESERVED_NAMES.contains(&session)
}

fn invalid_session_id(session: &str) -> SessionError {
    SessionError::InvalidId {
        id: session.to_string(),
    }
}

/// Makes a first session's new folders survive power loss, where the platform can sync a directory. Best effort:
/// a platform that cannot open a directory as a file keeps the session working without the extra guarantee.
fn sync_new_directories(root: &Path) {
    for directory in [root.join("sessions"), root.to_path_buf()] {
        let _ = std::fs::File::open(&directory).and_then(|handle| handle.sync_all());
    }
}

fn storage_error(operation: &str, path: &Path, error: impl Display) -> SessionError {
    SessionError::Storage {
        message: format!("could not {operation} {}: {error}", path.display()),
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "model_cache_tests.rs"]
mod model_cache_tests;

#[cfg(test)]
#[path = "session_state_tests.rs"]
mod shared_tests;
