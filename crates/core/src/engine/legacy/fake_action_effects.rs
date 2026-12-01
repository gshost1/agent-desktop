use super::fake_adapter::FakeAdapter;
use crate::{AdapterError, KeyCombo, WindowInfo};

#[derive(Default)]
pub(super) struct FakeActionEffects {
    pub(super) on_action: Option<fn(&FakeAdapter)>,
    pub(super) on_read: Option<fn(&FakeAdapter)>,
    pub(super) fail_reads: bool,
    pub(super) menubar_error: Option<AdapterError>,
    pub(super) menubar_reads: usize,
    pub(super) keys: Vec<(WindowInfo, KeyCombo)>,
    pub(super) last_token: Option<String>,
}
