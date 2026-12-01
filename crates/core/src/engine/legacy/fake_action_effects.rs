use super::fake_adapter::FakeAdapter;
use super::fake_read_effects::FakeReadEffects;
use super::fake_renderer::FakeRenderer;
use crate::{KeyCombo, WindowInfo};

#[derive(Default)]
pub(super) struct FakeActionEffects {
    pub(super) on_action: Option<fn(&FakeAdapter)>,
    pub(super) on_read: Option<fn(&FakeAdapter)>,
    pub(super) fail_reads: bool,
    pub(super) reads: FakeReadEffects,
    pub(super) renderer: FakeRenderer,
    pub(super) keys: Vec<(WindowInfo, KeyCombo)>,
    pub(super) last_token: Option<String>,
}
