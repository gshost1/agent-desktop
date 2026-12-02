use super::ref_number::RefNumber;
use super::ref_owner::RefOwner;
use super::session_error::SessionError;
use crate::contract::app_id::AppId;
use crate::contract::app_model::AppModel;

/// What one session (one caller) keeps between commands.
///
/// A command reads and changes the state, then calls `commit` once, and prints its reply only after `commit`
/// succeeds; when `commit` fails the command prints the error instead, so no ref reaches the caller unless it is
/// durable. A persistent store holds an exclusive session lock from the moment it reads the state until it is
/// dropped, so two commands of one session never hand out the same number, and a command that fails before
/// `commit` leaves the stored session as it was.
///
/// Identity: a node is keyed by its app's `pid`, `started_ms` and `NodeId`; the app's name and bundle id are carried for
/// display and never change which number a node has. Cursors are keyed by `pid` and `started_ms`, so an app
/// relaunched under a reused pid starts without a cursor.
pub trait SessionState {
    /// The number `number` would give the next new node, without giving it out.
    fn next_number(&self) -> RefNumber;
    /// The ref for this node, giving it the next number if it has none. Call it when the node is printed. A store
    /// whose counter is exhausted returns `RefNumber(0)` and refuses the next `commit`.
    fn number(&mut self, owner: &RefOwner) -> RefNumber;
    /// The ref this node already has, without giving it one.
    fn existing(&self, owner: &RefOwner) -> Option<RefNumber>;
    /// The node a ref names, or `None` for a number this session never gave.
    fn owner(&self, number: RefNumber) -> Option<RefOwner>;
    /// The most recent role and name printed for a ref, without mutable control state.
    fn ref_identity(&self, _number: RefNumber) -> Option<String> {
        None
    }
    fn remember_ref_identity(&mut self, _number: RefNumber, _identity: String) {}
    /// The model version this caller last saw of this app.
    fn cursor(&self, app: &AppId) -> Option<u64>;
    /// Records the exact model this caller was shown and moves its cursor to that model's version.
    fn record_view(&mut self, model: &AppModel);
    /// The model the caller was shown at exactly this version, when it is still held.
    fn model(&self, _app: &AppId, _version: u64) -> Option<AppModel> {
        None
    }
    /// The newest model this caller was shown for this app instance, when it is still held.
    fn latest_model(&self, _app: &AppId) -> Option<AppModel> {
        None
    }
    /// The app of the last view printed to this caller.
    fn current_app(&self) -> Option<AppId>;
    fn set_current_app(&mut self, app: &AppId);
    fn clear_current_app(&mut self) {}
    /// Pinned notes, oldest first.
    fn notes(&self) -> Vec<String>;
    /// Pins a note and returns how many are now kept; the oldest go while there are already `MAX_NOTES`.
    fn add_note(&mut self, text: &str) -> Result<usize, SessionError>;
    fn clear_notes(&mut self);
    /// Makes this command's changes durable.
    fn commit(&mut self) -> Result<(), SessionError>;
}
