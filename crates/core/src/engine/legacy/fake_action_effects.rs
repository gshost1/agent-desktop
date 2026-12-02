use super::fake_adapter::FakeAdapter;
use super::fake_read_effects::FakeReadEffects;
use super::fake_renderer::FakeRenderer;
use super::fake_system::FakeSystemEffects;

#[derive(Default)]
pub(super) struct FakeActionEffects {
    pub(super) on_action: Option<fn(&FakeAdapter)>,
    pub(super) on_read: Option<fn(&FakeAdapter)>,
    pub(super) fail_reads: bool,
    pub(super) reads: FakeReadEffects,
    pub(super) renderer: FakeRenderer,
    pub(super) system: FakeSystemEffects,
    pub(super) last_token: Option<String>,
    pub(super) reads_at_action: Option<usize>,
    pub(super) post_dispatch_live_error: Option<crate::AdapterError>,
}
