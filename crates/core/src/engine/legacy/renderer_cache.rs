use super::live_app::LiveApp;
use crate::{Deadline, PlatformAdapter, ProcessId, ProcessIdentity, RendererKind};
use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime};

const ACTIVATION_COOLDOWN: Duration = Duration::from_secs(30);

#[derive(Clone, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum RendererCache {
    #[default]
    Unchecked,
    Checked {
        kind: Option<RendererKind>,
        activated: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retry_activation_at: Option<SystemTime>,
    },
}

impl RendererCache {
    pub(super) fn probe(
        &mut self,
        adapter: &dyn PlatformAdapter,
        pid: ProcessId,
        deadline: Deadline,
    ) -> bool {
        if matches!(self, Self::Unchecked)
            && let Ok(kind) = adapter.renderer_kind(pid, deadline)
        {
            *self = Self::Checked {
                kind,
                activated: false,
                retry_activation_at: None,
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
            retry_activation_at,
        } = self
        else {
            return false;
        };
        if activate
            && !*activated
            && retry_activation_at.is_none_or(|retry_at| SystemTime::now() >= retry_at)
            && let Some(instance) = &app.info.process_instance
        {
            let result = adapter
                .acquire_interaction_lease(deadline)
                .and_then(|lease| {
                    let process = ProcessIdentity::new(app.info.pid, instance);
                    adapter.activate_renderer_accessibility(process, &lease)
                });
            match result {
                Ok(()) => {
                    *activated = true;
                    *retry_activation_at = None;
                }
                Err(error) => {
                    *retry_activation_at = SystemTime::now().checked_add(ACTIVATION_COOLDOWN);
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
