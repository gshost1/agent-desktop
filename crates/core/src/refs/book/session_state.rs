use super::ref_number::RefNumber;
use super::ref_owner::RefOwner;
use super::session_error::SessionError;
use crate::contract::app_id::AppId;

/// What one session (one caller) keeps between commands. A command reads and changes it, then calls `commit`
/// once; a store that persists writes there, so a command that fails before `commit` leaves the session as it was.
pub trait SessionState {
    /// The ref for this node, giving it the next number if it has none. Call it when the node is printed.
    fn number(&mut self, owner: &RefOwner) -> RefNumber;
    /// The ref this node already has, without giving it one.
    fn existing(&self, owner: &RefOwner) -> Option<RefNumber>;
    /// The node a ref names, or `None` for a number this session never gave.
    fn owner(&self, number: RefNumber) -> Option<RefOwner>;
    /// The model version this caller last saw of this app.
    fn cursor(&self, app: &AppId) -> Option<u64>;
    fn set_cursor(&mut self, app: &AppId, version: u64);
    /// The app of the last view printed to this caller.
    fn current_app(&self) -> Option<AppId>;
    fn set_current_app(&mut self, app: &AppId);
    /// Pinned notes, oldest first.
    fn notes(&self) -> Vec<String>;
    /// Pins a note and returns how many are now kept; the oldest goes when there were already `MAX_NOTES`.
    fn add_note(&mut self, text: &str) -> Result<usize, SessionError>;
    fn clear_notes(&mut self);
    /// Makes this command's changes durable.
    fn commit(&mut self) -> Result<(), SessionError>;
}
