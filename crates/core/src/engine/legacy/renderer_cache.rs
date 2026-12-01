use super::live_app::LiveApp;
use crate::{Deadline, PlatformAdapter, ProcessId, ProcessIdentity, RendererKind};
use serde::{Deserialize, Serialize};

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum RendererCache {
    #[default]
    Unchecked,
    Checked {
        kind: Option<RendererKind>,
        activated: bool,
    },
}

impl RendererCache {
    pub(super) fn probe(
        &mut self,
        adapter: &dyn PlatformAdapter,
        pid: ProcessId,
        deadline: Deadline,
    ) -> bool {
        if matches!(self, Self::Unchecked) {
            *self = Self::Checked {
                kind: adapter.renderer_kind(pid, deadline).ok().flatten(),
                activated: false,
            };
            return true;
        }
        false
    }

    pub(super) fn request_accessibility(
        &mut self,
        adapter: &dyn PlatformAdapter,
        app: &LiveApp,
        activate: bool,
        deadline: Deadline,
    ) -> bool {
        let Self::Checked {
            kind: Some(RendererKind::Chromium),
            activated,
        } = self
        else {
            return false;
        };
        if activate
            && !*activated
            && let Some(instance) = &app.info.process_instance
        {
            let result = adapter
                .acquire_interaction_lease(deadline)
                .and_then(|lease| {
                    let process = ProcessIdentity::new(app.info.pid, instance);
                    adapter.activate_renderer_accessibility(process, &lease)
                });
            match result {
                Ok(()) => *activated = true,
                Err(error) => {
                    tracing::debug!(code = %error.code.as_str(), "Renderer activation did not complete before snapshot");
                }
            }
        }
        true
    }
}

#[cfg(test)]
#[path = "renderer_cache_tests.rs"]
mod tests;
