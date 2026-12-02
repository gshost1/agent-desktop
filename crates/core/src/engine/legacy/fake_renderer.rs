use crate::{AdapterError, ProcessIdentity, RendererKind};

#[derive(Default)]
pub(super) struct FakeRenderer {
    pub(super) kind: Option<RendererKind>,
    pub(super) probe_error: Option<AdapterError>,
    pub(super) probes: usize,
    pub(super) activations: Vec<ProcessIdentity>,
    pub(super) activation_error: Option<AdapterError>,
    pub(super) observation_flags: Vec<bool>,
    pub(super) rows_unread: Vec<bool>,
}

impl FakeRenderer {
    pub(super) fn probe(&mut self) -> Result<Option<RendererKind>, AdapterError> {
        self.probes += 1;
        match &self.probe_error {
            Some(error) => Err(error.clone()),
            None => Ok(self.kind),
        }
    }
}
