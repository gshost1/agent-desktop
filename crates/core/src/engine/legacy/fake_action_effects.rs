use super::fake_adapter::FakeAdapter;
use crate::{KeyCombo, WindowInfo};

#[derive(Default)]
pub(super) struct FakeActionEffects {
    pub(super) on_action: Option<fn(&FakeAdapter)>,
    pub(super) on_read: Option<fn(&FakeAdapter)>,
    pub(super) fail_reads: bool,
    pub(super) keys: Vec<(WindowInfo, KeyCombo)>,
    pub(super) last_token: Option<String>,
}
