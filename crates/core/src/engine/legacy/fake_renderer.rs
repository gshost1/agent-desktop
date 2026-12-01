use crate::{ProcessIdentity, RendererKind};

#[derive(Default)]
pub(super) struct FakeRenderer {
    pub(super) kind: Option<RendererKind>,
    pub(super) probes: usize,
    pub(super) activations: Vec<ProcessIdentity>,
    pub(super) observation_flags: Vec<bool>,
}
